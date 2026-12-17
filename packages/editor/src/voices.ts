/** Whose voice is shown on the notes: the singer's of the song (vocal trace, pitch line) and one's own (singing along). */
import { arrange, inOctaveOfNotes } from '@uk/editor-view';
import type { PitchTrack, Scene } from '@uk/editor-view';
import type { EditorVoices, MicrophoneMessage, Source } from './audio.ts';
import { errorText } from './desk.ts';
import type { Desk } from './desk.ts';
import { settingKeys } from './host.ts';
import type { MicrophoneUse, MicState } from './microphone.ts';
import { trailFile } from './trail.ts';

export type Tolerance = 1 | 2 | 3;
export const TOLERANCES: readonly Tolerance[] = [1, 2, 3];

export interface VoicesState extends MicState {
  readonly singing: boolean;
  /** What was sung is there, and is shown. */
  readonly hasSung: boolean;
  readonly sungShown: boolean;
  readonly tolerance: Tolerance;
  readonly tracing: boolean;
  readonly traceShown: boolean;
  readonly pitchLine: boolean;
  /** They take a moment to be worked out. */
  readonly traceLoading: boolean;
  readonly lineLoading: boolean;
}

/** What is kept for all songs. */
export type VoiceSettings = Pick<VoicesState, 'micId' | 'micGain' | 'tolerance' | 'pitchLine'>;

export const FIRST_VOICES: VoicesState = {
  microphones: [], micId: null, micGain: 1, micOpen: 'no', singing: false, hasSung: false, sungShown: true, tolerance: 3,
  tracing: false, traceShown: false, pitchLine: false, traceLoading: false, lineLoading: false,
};

export function readVoices(json: string | null): VoiceSettings {
  let stored: Partial<Record<keyof VoiceSettings, unknown>> = {};
  try {
    stored = JSON.parse(json ?? '{}') ?? {};
  } catch { /* not ours */ }
  const { micId, micGain, tolerance, pitchLine } = stored;
  return {
    micId: typeof micId === 'string' ? micId : null,
    micGain: typeof micGain === 'number' && micGain >= 0 && micGain <= 2 ? micGain : FIRST_VOICES.micGain,
    tolerance: TOLERANCES.find(t => t === tolerance) ?? FIRST_VOICES.tolerance,
    pitchLine: pitchLine === true,
  };
}

/** The core tells about 30 pitches a second. */
const STEP_MS = 1000 / 30;
/** A longer way between two pitches is a jump. */
const LONGEST_STEP_MS = 150;

/** What was sung, in song order. What is sung again takes the place of what was there. */
export class SungTrack implements PitchTrack {
  readonly timesMs: number[] = [];
  readonly pitches: number[] = [];
  /** As they were sung right then, not smoothed. */
  readonly rawPitches: number[] = [];
  readonly stepMs = STEP_MS;
  #last = -Infinity;

  /** `pitch` null: nobody sang. */
  add(ms: number, pitch: number | null, raw = pitch): void {
    const goesOn = ms >= this.#last && ms - this.#last <= LONGEST_STEP_MS;
    const from = goesOn ? this.#last : ms - STEP_MS / 2;
    this.#last = ms;
    let place = this.timesMs.length;
    while (place > 0 && this.timesMs[place - 1]! > from) place--;
    let end = place;
    while (end < this.timesMs.length && this.timesMs[end]! <= ms) end++;
    const put = (row: number[], value: number | null) => row.splice(place, end - place, ...(pitch === null ? [] : [value ?? pitch]));
    put(this.timesMs, ms);
    put(this.pitches, pitch);
    put(this.rawPitches, raw);
  }

  clear(): void {
    this.timesMs.length = 0;
    this.pitches.length = 0;
    this.rawPitches.length = 0;
    this.#last = -Infinity;
  }
}

export class VoicesTool {
  readonly sung = new SungTrack();

  readonly #desk: Desk;
  readonly #voices: EditorVoices;
  readonly #mic: MicrophoneUse;
  readonly #redraw: () => void;
  readonly #lines = new Map<Source, Promise<PitchTrack>>();
  #trace: PitchTrack | null = null;
  #line: PitchTrack | null = null;
  #editedLine: PitchTrack | null = null;
  /** Counts the sources written anew: an answer from before is of no use. */
  #version = 0;
  #shown: { readonly of: readonly unknown[]; readonly track: PitchTrack | null } = { of: [], track: null };
  #recorded: { readonly of: readonly unknown[]; readonly track: PitchTrack | null } = { of: [], track: null };
  readonly #use = {
    heard: (message: MicrophoneMessage) => this.#heard(message),
    lost: () => this.#desk.set({ singing: false }),
  };

  constructor(desk: Desk, voices: EditorVoices, mic: MicrophoneUse, redraw: () => void) {
    this.#desk = desk;
    this.#voices = voices;
    this.#mic = mic;
    this.#redraw = redraw;
  }

  #set(changes: Partial<VoicesState>): void {
    this.#desk.set(changes);
    this.#redraw();
  }

  /** What is kept for all songs. */
  store(): void {
    const { micId, micGain, tolerance, pitchLine } = this.#desk.state();
    this.#desk.host.settings.write(settingKeys.voices, JSON.stringify({ micId, micGain, tolerance, pitchLine })).catch(() => {});
  }

  // ──── Singing along ────

  async toggleSinging(): Promise<void> {
    const { singing, record } = this.#desk.state();
    // The recording has the microphone
    if (record) return;
    if (singing) {
      this.#set({ singing: false });
      return this.#mic.release();
    }
    this.#set({ singing: true, sungShown: true, tracing: false, traceShown: false });
    if (!await this.#mic.take(this.#use) && !this.#mic.isUsedBy(this.#use)) this.#set({ singing: false });
  }

  #heard({ songMs, note, pitch }: MicrophoneMessage): void {
    if (songMs === null) return;
    this.sung.add(songMs, note, pitch);
    const hasSung = this.sung.timesMs.length > 0;
    if (hasSung !== this.#desk.state().hasSung) this.#desk.set({ hasSung });
  }

  toggleSung(): void {
    const { hasSung, sungShown } = this.#desk.state();
    if (hasSung) this.#set({ sungShown: !sungShown });
  }

  clearSung(): void {
    this.sung.clear();
    this.#set({ hasSung: false });
  }

  /** Into the engine's folder for downloads; it keeps the last five of a song. */
  async exportSung(): Promise<void> {
    const { editor, tolerance, hasSung } = this.#desk.state();
    if (!hasSung) return;
    try {
      const { filename } = await this.#desk.engine.saveMicTrail(this.#desk.id, trailFile(editor, arrange(editor).sung, this.sung, tolerance));
      if (!this.#desk.closed()) this.#desk.tell('editor.sung_exported', `downloads/${filename}`);
    } catch (error) {
      if (!this.#desk.closed()) this.#desk.tell('editor.failed', errorText(error));
    }
  }

  async chooseMicrophone(id: string): Promise<void> {
    await this.#mic.choose(id);
    this.store();
  }

  setGain(gain: number): void {
    this.#mic.setGain(gain);
    this.store();
  }

  setTolerance(tolerance: Tolerance): void {
    this.#set({ tolerance });
    this.store();
  }

  // ──── The song's voice ────

  toggleTrace(): void {
    const { tracing, has, source, record } = this.#desk.state();
    if (record) return;
    if (tracing) return this.#set({ tracing: false, traceShown: false });
    if (!has.has('vocals')) return this.#desk.tell('editor.no_source');
    if (this.#desk.state().singing) void this.toggleSinging();
    // The trace is of the untouched vocals: the edited ones beside it would only confuse
    if (source === 'edited') this.#desk.hear(has.has('original') ? 'original' : 'vocals');
    this.#set({ tracing: true, traceShown: true });
    void this.#loadTrace();
  }

  toggleTraceShown(): void {
    const { has, traceShown } = this.#desk.state();
    if (!has.has('vocals')) return this.#desk.tell('editor.no_source');
    this.#set({ traceShown: !traceShown });
    if (!traceShown) void this.#loadTrace();
  }

  togglePitchLine(): void {
    const { has, pitchLine } = this.#desk.state();
    if (!pitchLine && !has.has('vocals')) return this.#desk.tell('editor.no_source');
    this.#set({ pitchLine: !pitchLine });
    this.store();
    void this.loadLines();
  }

  async #loadTrace(): Promise<void> {
    if (this.#trace || this.#desk.state().traceLoading || !this.#ready()) return;
    const version = this.#version;
    this.#desk.set({ traceLoading: true });
    const trace = await this.#voices.vocalTrace('vocals').catch(error => this.#failed(error));
    this.#desk.set({ traceLoading: false });
    if (version !== this.#version) return this.#desk.state().traceShown ? this.#loadTrace() : undefined;
    this.#trace = trace;
    if (trace) this.#redraw();
    else this.#set({ tracing: false, traceShown: false });
  }

  /** The thin lines, if they are shown: of the untouched vocals, and of what was sung again. */
  async loadLines(): Promise<void> {
    const { pitchLine, has, editor } = this.#desk.state();
    if (!pitchLine || !this.#ready()) return;
    const version = this.#version;
    const recorded = has.has('edited') && editor.chart.cleanup.some(range => range.recorded);
    if (!this.#line && has.has('vocals')) {
      this.#desk.set({ lineLoading: true });
      const line = await this.#lineOf('vocals');
      if (this.#desk.closed()) return;
      this.#desk.set({ lineLoading: false });
      if (version !== this.#version) return;
      if (!line) return this.#set({ pitchLine: false });
      this.#line = line;
      this.#redraw();
    }
    if (!recorded || this.#editedLine) return;
    const line = await this.#lineOf('edited');
    if (version !== this.#version || this.#desk.closed()) return;
    this.#editedLine = line;
    this.#redraw();
  }

  async #lineOf(source: Source): Promise<PitchTrack | null> {
    const loading = this.#lines.get(source) ?? this.#voices.pitchLine(source);
    this.#lines.set(source, loading);
    try {
      return await loading;
    } catch (error) {
      this.#lines.delete(source);
      return this.#failed(error);
    }
  }

  #ready(): boolean {
    return this.#desk.state().sound === 'ready' && !this.#desk.closed();
  }

  #failed(error: unknown): null {
    if (!this.#desk.closed()) this.#desk.tell('editor.voice_failed', errorText(error));
    return null;
  }

  /** The sound is there for the first time, or these sources are new. */
  sourcesChanged(...sources: Source[]): void {
    this.#version++;
    for (const source of sources) this.#lines.delete(source);
    if (sources.includes('vocals')) this.#trace = this.#line = null;
    if (sources.includes('edited')) this.#editedLine = null;
    if (this.#desk.state().traceShown) void this.#loadTrace();
    void this.loadLines();
  }

  /** Another tool needs the notes and the microphone for itself. */
  stop(): void {
    if (this.#desk.state().singing) void this.toggleSinging();
    if (this.#desk.state().tracing) this.#set({ tracing: false, traceShown: false });
  }

  // ──── For the canvas ────

  /** The vocal trace as it is drawn: in the notes' octave. null while it is hidden. */
  trace(): PitchTrack | null {
    const { traceShown, editor } = this.#desk.state();
    if (!traceShown || !this.#trace) return null;
    const of = [this.#trace, editor.chart, editor.activeSinger];
    if (of.some((value, i) => value !== this.#shown.of[i])) {
      this.#shown = { of, track: inOctaveOfNotes(editor, arrange(editor).sung, this.#trace) };
    }
    return this.#shown.track;
  }

  #recordedLine(): PitchTrack | null {
    const { cleanup } = this.#desk.state().editor.chart;
    const line = this.#editedLine;
    if (!line) return null;
    if (this.#recorded.of[0] !== line || this.#recorded.of[1] !== cleanup) {
      const ranges = cleanup.filter(range => range.recorded);
      const inside = Array.from(line.timesMs, (_, i) => i).filter(i => ranges.some(r => line.timesMs[i]! >= r.startMs && line.timesMs[i]! <= r.endMs));
      this.#recorded = { of: [line, cleanup], track: { ...line, timesMs: inside.map(i => line.timesMs[i]!), pitches: inside.map(i => line.pitches[i]!) } };
    }
    return this.#recorded.track;
  }

  scene(): Pick<Scene, 'pitchLine' | 'recordedPitchLine' | 'voice' | 'mic' | 'tolerance' | 'hollow'> {
    const { singing, hasSung, sungShown, tolerance, tracing, pitchLine } = this.#desk.state();
    return {
      pitchLine: pitchLine ? this.#line : null, recordedPitchLine: pitchLine ? this.#recordedLine() : null,
      voice: this.trace(), mic: hasSung && sungShown ? this.sung : null, tolerance, hollow: (singing && sungShown) || tracing,
    };
  }
}
