/** An engine, a sound and an app that only pretend: for the tests and the demo page. */
import { isNote, notesToUltrastar, tagsHeader } from '@uk/chart';
import { openChart } from '@uk/editor-model';
import type { Peaks } from '@uk/editor-view';
import type { CleanupSegment, EditorData, EditorNote, HeaderEntry, TagsAndDraft } from '@uk/engine-client';
import type { Addresses, AudioPlan, EditorAudio, Mix, PlaybackMessage, SongRange, Source } from '../src/audio.ts';
import type { EditorEngine } from '../src/engine.ts';
import type { SettingsStore } from '../src/host.ts';

// ──── The engine ────

export interface FakeSong {
  title: string;
  artist: string;
  language: string;
  tags: string[];
  draft: boolean;
  text: string;
  bpm: number;
  gapMs: number;
  seconds: number;
  cleanup: CleanupSegment[];
}

const header = (text: string, key: string): string => new RegExp(`^\\uFEFF?#${key}:(.*)`, 'mi').exec(text)?.[1]?.trim() ?? '';
const number = (text: string, key: string): number => parseFloat(header(text, key).replace(',', '.'));

export function songOf(text: string, seconds = 240): FakeSong {
  const { song } = openChart({ ultrastar_content: text, bpm: 300, gap_ms: 0, audio_duration: seconds });
  return {
    ...song, tags: [...song.tags], text, seconds, cleanup: [],
    bpm: number(text, 'BPM') || 300, gapMs: Math.trunc(number(text, 'GAP')) || 0,
  };
}

/** What the engine writes into the song's file. */
const fileOf = (song: FakeSong, notes: readonly EditorNote[], headers: readonly HeaderEntry[]): string => [
  `#TITLE:${song.title}`, `#ARTIST:${song.artist}`, `#LANGUAGE:${song.language}`, `#BPM:${song.bpm}`, `#GAP:${song.gapMs}`,
  ...headers.map(h => `#${h.key}:${h.value}`), `#TAGS:${tagsHeader(song.tags, song.draft)}`, notesToUltrastar(notes), 'E',
].join('\n');

type Answer<K extends keyof EditorEngine> = EditorEngine[K] extends (...args: never[]) => Promise<infer T> ? T : never;

export class FakeEngine implements EditorEngine {
  readonly songs: Record<string, FakeSong>;
  readonly calls: string[] = [];
  /** Each call fails with this. */
  failure: string | null = null;
  onlyWritingFails = false;
  /** Each call waits for this. */
  wait: () => Promise<void> = () => Promise.resolve();
  sources = { has_vocals: true, has_original: true, has_edited_vocal: false };

  constructor(songs: Record<string, FakeSong>) {
    this.songs = songs;
  }

  async #answer(call: string, id: string, { reads = false } = {}): Promise<FakeSong> {
    this.calls.push(call);
    await this.wait();
    if (this.failure && !(reads && this.onlyWritingFails)) throw Object.assign(new Error(this.failure), { detail: this.failure });
    const song = this.songs[id];
    if (!song) throw new Error(`no song ${id}`);
    return song;
  }

  readonly getEditorData = async (id: string): Promise<EditorData> => {
    const song = await this.#answer('load', id, { reads: true });
    return {
      status: 'ok', session_id: id, bpm: song.bpm, gap_ms: song.gapMs, beat_phase_ms: 0, audio_duration: song.seconds, syllable_timings: [],
      ultrastar_content: song.text, vocal_url: '', has_edits: false, edit_count: 0, last_saved: null, cleanup_segments: song.cleanup,
      cleaned_audio_available: false, has_vocal_splice: false, has_original_demucs: false, pitch_line_blue: null, pitch_line_green: null,
      ...this.sources,
    } as EditorData;
  };

  readonly saveEditorState = async (
    id: string, notes: readonly EditorNote[], bpm: number, gapMs: number, headers: readonly HeaderEntry[] = [],
    cleanup: readonly CleanupSegment[] = [],
  ): Promise<Answer<'saveEditorState'>> => {
    const song = await this.#answer('save', id);
    Object.assign(song, { bpm, gapMs, cleanup: [...cleanup] });
    song.text = fileOf(song, notes, headers);
    return { status: 'ok', session_id: id } as Answer<'saveEditorState'>;
  };

  readonly updateMetadata = async (
    id: string, artist: string, title: string, language?: string, second?: string | null,
  ): Promise<Answer<'updateMetadata'>> => {
    const song = await this.#answer(`metadata ${artist} - ${title} ${language} ${second}`, id);
    Object.assign(song, { artist, title });
    return {} as Answer<'updateMetadata'>;
  };

  readonly setSongTags = async (id: string, changes: Partial<TagsAndDraft>): Promise<TagsAndDraft> => {
    const song = await this.#answer(`tags ${changes.tags?.join()} ${changes.draft}`, id);
    Object.assign(song, changes);
    return { tags: song.tags, draft: song.draft };
  };

  readonly getAudioUrl: EditorEngine['getAudioUrl'] = (id, type) => `fake://${id}/${type}`;
}

// ──── The sound ────

export interface FakeAudioOptions {
  readonly now: () => number;
  readonly durationMs: number;
  /** How far ahead its messages are, as with a real sound buffer. */
  readonly latencyMs?: number;
  readonly peaks?: (source: Source) => Peaks;
}

/** Plays nothing, but says what a core would say. `tick` has to be called about 20 times a second. */
export class FakeAudio implements EditorAudio {
  readonly calls: string[] = [];
  mix: Mix | null = null;
  plan: AudioPlan | null = null;
  addresses: Addresses | null = null;
  failure: string | null = null;

  readonly #options: FakeAudioOptions;
  readonly #listeners = new Set<(message: PlaybackMessage) => void>();
  #playing = false;
  #position = 0;
  #since = 0;
  #speed = 1;
  #loop: SongRange | null = null;
  #jump = 0;
  #jumpAt = 0;

  constructor(options: FakeAudioOptions) {
    this.#options = options;
  }

  async #call(text: string): Promise<void> {
    this.calls.push(text);
    if (this.failure) throw new Error(this.failure);
  }

  #now(): number {
    const loop = this.#loop;
    const songMs = this.#position + (this.#options.now() - this.#since) * this.#speed;
    if (!this.#playing) return this.#position;
    if (!loop || this.#position >= loop.endMs || songMs < loop.endMs) return songMs;
    return loop.startMs + (songMs - loop.endMs) % (loop.endMs - loop.startMs);
  }

  #say(): void {
    const message: PlaybackMessage = {
      playing: this.#playing, atMs: this.#options.now() + (this.#options.latencyMs ?? 60), positionMs: this.#now(), speed: this.#speed,
      loop: this.#loop, jump: this.#jump, jumpAtMs: this.#jumpAt,
    };
    for (const listener of this.#listeners) listener(message);
  }

  #change(change: () => void): void {
    this.#position = this.#now();
    this.#since = this.#options.now();
    change();
    this.#jump++;
    this.#jumpAt = this.#options.now() + (this.#options.latencyMs ?? 60);
    this.#say();
  }

  tick(): void {
    if (!this.#playing) return;
    if (this.#now() < this.#options.durationMs) return this.#say();
    this.#change(() => {
      this.#playing = false;
      this.#position = this.#options.durationMs;
    });
  }

  async open({ addresses }: { addresses: Addresses }): Promise<{ durationMs: number }> {
    await this.#call('open');
    this.addresses = addresses;
    return { durationMs: this.#options.durationMs };
  }

  async close(): Promise<void> {
    await this.#call('close');
    this.#playing = false;
  }

  onMessage(listener: (message: PlaybackMessage) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  async play(): Promise<void> {
    await this.#call('play');
    this.#change(() => {
      this.#playing = true;
      if (this.#position >= this.#options.durationMs) this.#position = 0;
    });
  }

  async pause(): Promise<void> {
    await this.#call('pause');
    this.#change(() => (this.#playing = false));
  }

  async seek(ms: number): Promise<void> {
    await this.#call(`seek ${Math.round(ms)}`);
    this.#change(() => (this.#position = ms));
  }

  async setLoop(loop: SongRange | null): Promise<void> {
    await this.#call(loop ? `loop ${Math.round(loop.startMs)}-${Math.round(loop.endMs)}` : 'loop off');
    this.#change(() => {
      this.#loop = loop;
      if (loop && this.#playing && this.#position >= loop.endMs) this.#position = loop.startMs;
    });
  }

  async setSpeed(speed: number): Promise<void> {
    await this.#call(`speed ${speed}`);
    this.#change(() => (this.#speed = speed));
  }

  async setMix(mix: Mix): Promise<void> {
    this.mix = mix;
    await this.#call(`mix ${mix.source} ${mix.song}`);
  }

  async setPlan(plan: AudioPlan): Promise<void> {
    this.plan = plan;
    await this.#call(`plan ${plan.tones.length} ${plan.clicks.length}`);
  }

  async scrub(ms: number | null): Promise<void> {
    await this.#call(ms === null ? 'scrub end' : `scrub ${Math.round(ms)}`);
    if (ms !== null) this.#position = ms;
    this.#since = this.#options.now();
    if (ms === null) this.#change(() => {});
  }

  async tone(pitch: number | null, lengthMs?: number): Promise<void> {
    await this.#call(pitch === null ? 'tone off' : `tone ${pitch}${lengthMs ? ` ${Math.round(lengthMs)}` : ''}`);
  }

  async peaks(source: Source): Promise<Peaks> {
    await this.#call(`peaks ${source}`);
    return this.#options.peaks?.(source) ?? { values: new Float32Array(16), perSecond: 1 };
  }

  async reload(source: Source): Promise<void> {
    await this.#call(`reload ${source}`);
  }
}

const PEAKS_PER_SECOND = 750;

/** A waveform that is loud where the chart has notes. */
export function madeUpPeaks({ text, bpm, gapMs, seconds }: FakeSong, quiet = 0): Peaks {
  const values = new Float32Array(Math.ceil(seconds * PEAKS_PER_SECOND)).fill(quiet);
  const { chart } = openChart({ ultrastar_content: text, bpm, gap_ms: gapMs, audio_duration: seconds });
  const at = (beat: number) => Math.round((gapMs / 1000 + beat * 15 / bpm) * PEAKS_PER_SECOND);
  for (const note of chart.notes.filter(isNote)) {
    const [from, to] = [at(note.startBeat), at(note.startBeat + note.duration)];
    for (let i = Math.max(0, from); i < Math.min(to, values.length); i++) {
      const place = (i - from) / (to - from);
      values[i] = Math.max(quiet, Math.min(1, place * 8, (1 - place) * 3) * (0.55 + 0.3 * Math.abs(Math.sin(i * 0.9)) + 0.1 * Math.sin(i / 40)));
    }
  }
  return { values, perSecond: PEAKS_PER_SECOND };
}

// ──── The app ────

export function memorySettings(values = new Map<string, string>()): SettingsStore & { readonly values: Map<string, string> } {
  return {
    values,
    read: async key => values.get(key) ?? null,
    write: async (key, value) => void values.set(key, value),
  };
}
