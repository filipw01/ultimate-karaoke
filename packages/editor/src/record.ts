/** Singing a silenced part again: the song plays, the core records, and what was sung takes the part's place in the edited vocals. */
import { cleanupById, loopRange, setRecorded } from '@uk/editor-model';
import type { EditorVoices, SongRange } from './audio.ts';
import { errorText } from './desk.ts';
import type { Desk } from './desk.ts';
import { divideWords, lines } from './generate.ts';
import type { RegenerateTool } from './generate.ts';
import { languageCodes } from './languages.ts';
import type { MicrophoneUse } from './microphone.ts';
import type { Message } from './texts.ts';
import type { Take } from './vocals.ts';

export interface RecordState {
  /** The silenced part. */
  readonly id: number;
  readonly passage: SongRange;
  readonly phase: 'ready' | 'recording' | 'review';
  readonly take: Take | null;
  readonly playing: boolean;
  /** What the engine hears in the take. */
  readonly words: string;
  readonly hyphenated: boolean;
  readonly doing: 'words' | 'use' | null;
  readonly error: Message | null;
}

/** Of the song, before the passage. */
export const LEAD_IN_MS = 4000;

export class RecordTool {
  readonly #desk: Desk;
  readonly #voices: EditorVoices;
  readonly #mic: MicrophoneUse;
  readonly #regenerate: RegenerateTool;
  readonly #use = { heard: () => {}, lost: () => {} };
  /** Answers for a take that is gone come too late. */
  #run = 0;

  constructor(desk: Desk, voices: EditorVoices, mic: MicrophoneUse, regenerate: RegenerateTool) {
    this.#desk = desk;
    this.#voices = voices;
    this.#mic = mic;
    this.#regenerate = regenerate;
  }

  #put(changes: Partial<RecordState>): void {
    const { record } = this.#desk.state();
    if (record && !this.#desk.closed()) this.#desk.set({ record: { ...record, ...changes } });
  }

  /** While it records, the rest of the editor has to wait. */
  get recording(): boolean {
    return this.#desk.state().record?.phase === 'recording';
  }

  open(id: number): void {
    const range = cleanupById(this.#desk.state().editor, id);
    if (!range) return;
    if (this.#desk.state().sound !== 'ready') return this.#desk.tell('editor.no_sound');
    this.#desk.makeRoom();
    const { startMs, endMs } = range;
    this.#desk.set({
      record: { id, passage: { startMs, endMs }, phase: 'ready', take: null, playing: false, words: '', hyphenated: false, doing: null, error: null },
    });
    // To practise
    this.#desk.change(editor => loopRange(editor, range));
    this.#desk.seek(startMs);
    void this.#mic.take(this.#use);
  }

  /** What was sung and not used is gone. */
  close(): void {
    const { record } = this.#desk.state();
    if (!record) return;
    this.#run++;
    if (record.phase === 'recording') this.#voices.stopRecording({ keep: false }).catch(() => {});
    if (record.playing) this.#voices.playTake(false).catch(() => {});
    this.#desk.set({ record: null });
    this.#mic.release();
  }

  /** The chart changed: the part may be another one now. */
  check(): void {
    const { record, editor } = this.#desk.state();
    if (!record || record.doing === 'use') return;
    const range = cleanupById(editor, record.id);
    if (!range) return this.close();
    const { startMs, endMs } = range;
    if (startMs === record.passage.startMs && endMs === record.passage.endMs) return;
    this.again();
    this.#put({ passage: { startMs, endMs } });
  }

  async start(): Promise<void> {
    const { record, speed, micOpen } = this.#desk.state();
    if (record?.phase !== 'ready') return;
    if (micOpen !== 'yes') {
      if (!await this.#mic.take(this.#use)) return;
      return this.start();
    }
    const run = ++this.#run;
    this.#put({ phase: 'recording', error: null });
    const recording = this.#voices.record(record.passage, LEAD_IN_MS, speed);
    this.#mic.during(recording);
    let sound: Blob | null = null;
    let error: Message | null = null;
    try {
      sound = await recording;
    } catch (reason) {
      error = { key: 'editor.failed', args: [errorText(reason)] };
    }
    if (run !== this.#run) return;
    if (!sound) return this.#put({ phase: 'ready', error });
    this.#put({ phase: 'review', take: { ...record.passage, speed, sound }, words: '', hyphenated: false });
    await this.recognize();
  }

  /** `keep`: what was sung so far is the take. */
  stop(keep: boolean): void {
    if (this.recording) this.#voices.stopRecording({ keep }).catch(error => this.#desk.tell('editor.sound_failed', errorText(error)));
  }

  /** The take is thrown away, and everything is ready for another one. */
  again(): void {
    const { record } = this.#desk.state();
    if (record?.phase !== 'review') return;
    this.#run++;
    if (record.playing) this.#voices.playTake(false).catch(() => {});
    this.#put({ phase: 'ready', take: null, playing: false, words: '', hyphenated: false, doing: null, error: null });
  }

  async listen(): Promise<void> {
    const { record } = this.#desk.state();
    if (!record?.take) return;
    if (record.playing) return void this.#voices.playTake(false).catch(() => {});
    const run = this.#run;
    this.#put({ playing: true });
    await this.#voices.playTake(true).catch(error => this.#desk.tell('editor.sound_failed', errorText(error)));
    if (run === this.#run) this.#put({ playing: false });
  }

  /** The words of the take, divided into syllables if that works. */
  async recognize(): Promise<void> {
    const { record, editor } = this.#desk.state();
    if (!record?.take || record.doing) return;
    const run = this.#run;
    const put = (changes: Partial<RecordState>) => run === this.#run && this.#put(changes);
    const language = languageCodes(editor.song.language)[0] ?? 'auto';
    put({ doing: 'words', error: null });
    try {
      const { lyrics_lines: heard } = await this.#desk.engine.previewRecording(this.#desk.id, record.take.sound, language);
      const words = lines(heard.join('\n'));
      const divided = words && await divideWords(this.#desk, words, language).catch(() => '');
      put({ words: divided || words, hyphenated: !!divided, ...(!words && { error: { key: 'editor.words_none' } }) });
    } catch (error) {
      put({ error: { key: 'editor.failed', args: [errorText(error)] } });
    }
    put({ doing: null });
  }

  /** The take becomes part of the edited vocals, which are heard from now on. `notes`: then its words and notes are made. */
  async use({ notes = false } = {}): Promise<void> {
    const { record } = this.#desk.state();
    if (!record?.take || record.doing === 'use') return;
    if (record.playing) this.#voices.playTake(false).catch(() => {});
    const { id, take, words, hyphenated, passage } = record;
    const run = ++this.#run;
    this.#put({ doing: 'use', error: null });
    this.#desk.keepTake(take);
    this.#desk.change(editor => setRecorded(editor, id, true));
    const saved = await this.#desk.save();
    if (run !== this.#run || this.#desk.closed()) return;
    this.#put({ doing: null });
    // It is kept and tried again with the next save
    if (!saved) return this.#put({ error: { key: 'editor.not_saved' } });
    this.close();
    this.#desk.hear('edited');
    if (notes) this.#regenerate.open({ ...passage, of: 'cleanup' }, { words, hyphenated, source: 'edited' });
    else this.#desk.tell('editor.take_used');
  }
}
