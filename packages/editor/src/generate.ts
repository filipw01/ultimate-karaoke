/** Two panels over the roll that let the engine listen: the words and notes of a passage anew, and one note as its vibrato. */
import { isNote } from '@uk/chart';
import { loopRange, msAt, replaceRange, selectIds, splitByPitch } from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import type { SongRange, Source } from './audio.ts';
import { errorText } from './desk.ts';
import type { Desk } from './desk.ts';
import { DownloadDeclined } from './downloads.ts';
import { languageCodes } from './languages.ts';
import type { Message } from './texts.ts';

export interface Passage extends SongRange {
  readonly of: 'cleanup' | 'loop';
}

export interface Regenerate {
  readonly range: Passage;
  /** A code, or "auto". */
  readonly language: string;
  readonly source: Source;
  /** The words are divided into syllables as soon as they are recognized. */
  readonly hyphenate: boolean;
  readonly words: string;
  readonly hyphenated: boolean;
  /** 0 to 1. */
  readonly confidence: number | null;
  readonly doing: 'words' | 'hyphens' | 'notes' | null;
  readonly error: Message | null;
}

export type Sensitivity = 'subtle' | 'balanced' | 'strict';

/** What each choice asks of the engine. */
const SENSITIVITY = {
  subtle: { min_duration_sec: 0.55, target_slice_sec: 0.1, max_segments: 12, min_pitch_span: 1, min_run_frames: 1 },
  balanced: { min_duration_sec: 0.8, target_slice_sec: 0.16, max_segments: 8, min_pitch_span: 2, min_run_frames: 2 },
  strict: { min_duration_sec: 1, target_slice_sec: 0.22, max_segments: 6, min_pitch_span: 3, min_run_frames: 3 },
} as const satisfies Record<Sensitivity, object>;

export interface Vibrato {
  readonly noteId: number;
  readonly source: Source;
  readonly sensitivity: Sensitivity;
  readonly parts: readonly { readonly start_sec: number; readonly end_sec: number; readonly pitch: number }[];
  readonly doing: boolean;
  readonly error: Message | null;
}

/** What is heard now, if it is the voice alone. */
function bestSource(desk: Desk): Source {
  const { source, has } = desk.state();
  return source === 'edited' ? 'edited' : has.has('vocals') ? 'vocals' : 'original';
}

class NotSaved extends Error {}

/** The edited vocals have to be what is seen. */
const ready = async (desk: Desk, source: Source): Promise<void> => {
  if (source === 'edited' && !await desk.save()) throw new NotSaved();
};

/** null: the user knows, they said no to a download. */
export const told = (error: unknown): Message | null =>
  (error instanceof DownloadDeclined ? null : error instanceof NotSaved ? { key: 'editor.not_saved' } : { key: 'editor.failed', args: [errorText(error)] });

export const lines = (text: string): string => text.split('\n').map(line => line.trim()).filter(Boolean).join('\n');

/** The words with a - between their syllables. */
export async function divideWords({ engine }: Desk, words: string, language: string): Promise<string> {
  const { lines: divided, hyphenated } = await engine.hyphenateLyrics(lines(words), language === 'auto' ? 'en' : language);
  return lines(divided?.map(line => line.hyphenated).join('\n') || hyphenated || '') || lines(words);
}

export class RegenerateTool {
  readonly #desk: Desk;
  /** Answers for a panel that was closed or opened anew come too late. */
  #run = 0;

  constructor(desk: Desk) {
    this.#desk = desk;
  }

  /** `known`: words that are there already, and where they were heard. */
  open(range: Passage, known: Partial<Pick<Regenerate, 'words' | 'hyphenated' | 'source'>> = {}): void {
    const { editor } = this.#desk.state();
    if (range.endMs <= range.startMs) return;
    this.#desk.makeRoom();
    this.#run++;
    this.#desk.set({
      regenerate: {
        range, language: languageCodes(editor.song.language)[0] ?? 'auto', source: bestSource(this.#desk), hyphenate: true, words: '',
        hyphenated: false, confidence: null, doing: null, error: null, ...known,
      },
    });
    if (range.of === 'cleanup') this.#desk.change(before => loopRange(before, range));
  }

  close(): void {
    this.#run++;
    this.#desk.set({ regenerate: null });
  }

  set(changes: Partial<Pick<Regenerate, 'language' | 'source' | 'hyphenate' | 'words'>>): void {
    const { regenerate } = this.#desk.state();
    if (!regenerate) return;
    const emptied = changes.words !== undefined && !changes.words.trim();
    this.#desk.set({ regenerate: { ...regenerate, ...changes, ...(emptied && { hyphenated: false, confidence: null }) } });
  }

  /** One of the steps. `step` changes the panel through `put`, which does nothing once it is too late. */
  async #do(doing: NonNullable<Regenerate['doing']>, step: (now: Regenerate, put: (changes: Partial<Regenerate>) => boolean) => Promise<void>): Promise<void> {
    const { regenerate } = this.#desk.state();
    if (!regenerate || regenerate.doing) return;
    const run = this.#run;
    const put = (changes: Partial<Regenerate>): boolean => {
      const now = this.#desk.state().regenerate;
      if (run !== this.#run || !now || this.#desk.closed()) return false;
      this.#desk.set({ regenerate: { ...now, ...changes } });
      return true;
    };
    put({ doing, error: null });
    try {
      await step(regenerate, put);
    } catch (error) {
      put({ error: told(error) });
    }
    put({ doing: null });
  }

  recognize(): Promise<void> {
    return this.#do('words', async ({ range, language, source, hyphenate }, put) => {
      await ready(this.#desk, source);
      const { lyrics_lines: heard, confidence } = await this.#desk.engine.previewSegment(this.#desk.id, {
        start_ms: range.startMs, end_ms: range.endMs, language, audio_source: source, source_type: range.of,
      });
      const words = lines(heard.join('\n'));
      put({ words, hyphenated: false, confidence: words ? confidence : null, ...(!words && { error: { key: 'editor.words_none' } }) });
      if (!words || !hyphenate || !put({ doing: 'hyphens' })) return;
      // Without it the words are still there
      const divided = await divideWords(this.#desk, words, language).catch(() => null);
      if (divided) put({ words: divided, hyphenated: true });
    });
  }

  hyphenateWords(): Promise<void> {
    return this.#do('hyphens', async ({ words, language }, put) => {
      put({ words: await divideWords(this.#desk, words, language), hyphenated: true });
    });
  }

  /** The words as notes, in place of those of the passage. One undo step. */
  generate(): Promise<void> {
    return this.#do('notes', async ({ range, language, source, words, hyphenated }, put) => {
      await ready(this.#desk, source);
      const lyrics = hyphenated ? lines(words) : await divideWords(this.#desk, words, language);
      if (!put({ words: lyrics, hyphenated: true })) return;
      const part = await this.#desk.engine.generateSegment(this.#desk.id, {
        start_ms: range.startMs, end_ms: range.endMs, lyrics, language, audio_source: source,
      });
      if (!put({})) return;
      if (!part.notes.length) return void put({ error: { key: 'editor.refused_no_notes' } });
      this.close();
      this.#desk.change(editor => replaceRange(editor, range, part), { show: true });
    });
  }
}

/** The note, while it can be divided. */
export const vibratoNote = (editor: EditorState, id: number) => {
  const note = editor.chart.notes.filter(isNote).find(n => n.id === id);
  return note && !note.isRap && note.duration >= 2 ? note : null;
};

export class VibratoTool {
  readonly #desk: Desk;
  #run = 0;

  constructor(desk: Desk) {
    this.#desk = desk;
  }

  open(noteId: number): void {
    if (!vibratoNote(this.#desk.state().editor, noteId)) return;
    const sensitivity = this.#desk.state().vibrato?.sensitivity ?? 'balanced';
    this.#desk.makeRoom();
    this.#run++;
    this.#desk.set({
      vibrato: { noteId, source: bestSource(this.#desk), sensitivity, parts: [], doing: false, error: null },
    });
  }

  close(): void {
    this.#run++;
    this.#desk.set({ vibrato: null });
  }

  set(changes: Partial<Pick<Vibrato, 'source' | 'sensitivity'>>): void {
    const { vibrato } = this.#desk.state();
    if (vibrato && !vibrato.doing) this.#desk.set({ vibrato: { ...vibrato, ...changes, parts: [], error: null } });
  }

  async analyze(): Promise<void> {
    const { vibrato, editor } = this.#desk.state();
    const note = vibrato && vibratoNote(editor, vibrato.noteId);
    if (!note || vibrato.doing) return;
    const run = ++this.#run;
    const put = (changes: Partial<Vibrato>) => {
      const now = this.#desk.state().vibrato;
      if (run === this.#run && now && !this.#desk.closed()) this.#desk.set({ vibrato: { ...now, ...changes } });
    };
    put({ doing: true, parts: [], error: null });
    try {
      await ready(this.#desk, vibrato.source);
      const start_ms = Math.max(0, msAt(editor, note.startBeat));
      const { segments } = await this.#desk.engine.suggestVibrato(this.#desk.id, {
        start_ms, end_ms: Math.max(start_ms + 20, msAt(editor, note.startBeat + note.duration)), audio_source: vibrato.source,
        ...SENSITIVITY[vibrato.sensitivity],
      });
      put(segments.length < 2 ? { error: { key: 'editor.vibrato_none' } } : { parts: segments });
    } catch (error) {
      put({ error: told(error) });
    }
    put({ doing: false });
  }

  /** The note as one for each part. One undo step. */
  apply(): void {
    const { vibrato, editor } = this.#desk.state();
    if (!vibrato?.parts.length || !vibratoNote(editor, vibrato.noteId)) return;
    this.close();
    this.#desk.change(before => splitByPitch({ ...before, selection: selectIds([vibrato.noteId]) }, vibrato.parts), { show: true });
  }
}
