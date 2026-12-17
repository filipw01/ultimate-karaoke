/** The edited vocals: a file of the engine that has to fit the silenced ranges. */
import { audioEdits, lostRecordings } from '@uk/editor-model';
import type { CleanupRange } from '@uk/editor-model';
import type { AudioType, EditorData } from '@uk/engine-client';
import type { Source } from './audio.ts';
import type { EditorEngine } from './engine.ts';

export class EditedVocals {
  readonly #id: string;
  readonly #engine: Pick<EditorEngine, 'editVocal' | 'restoreSegment'>;
  readonly #data: EditorData;
  /** The ranges the file was made for. */
  #ranges: readonly CleanupRange[];
  #exist: boolean;
  #touched = false;

  constructor(id: string, engine: Pick<EditorEngine, 'editVocal' | 'restoreSegment'>, data: EditorData, ranges: readonly CleanupRange[]) {
    this.#id = id;
    this.#engine = engine;
    this.#data = data;
    this.#ranges = ranges;
    this.#exist = data.has_edited_vocal;
  }

  /** What the song has, and the engine's name for it. */
  sources(): ReadonlyMap<Source, AudioType> {
    const { has_vocals: vocals, has_original: original, has_original_demucs: untouched, has_edited_vocal: edited } = this.#data;
    const heard = this.#edited();
    return new Map<Source, AudioType>([
      // Sessions from before there were edited vocals have recordings in the vocals, and the untouched ones under another name
      ...(vocals ? [['vocals', untouched && !edited ? 'demucs' : 'vocals'] as const] : []),
      ...(vocals && heard ? [['edited', heard] as const] : []),
      ...(original ? [['original', 'original'] as const] : []),
    ]);
  }

  #edited(): AudioType | null {
    if (this.#exist) return 'edited';
    if (!this.#touched) return this.#data.cleaned_audio_available ? 'cleaned' : null;
    return this.#ranges.length ? 'vocals' : null;
  }

  #missing(ranges: readonly CleanupRange[]) {
    if (!this.#data.has_vocals || ranges === this.#ranges) return null;
    return {
      edits: audioEdits(this.#ranges, ranges, this.#exist),
      lost: this.#data.has_original_demucs ? lostRecordings(this.#ranges, ranges) : [],
      none: !ranges.length && this.#edited() !== null,
    };
  }

  /** Whether the file doesn't fit these ranges. */
  behind(ranges: readonly CleanupRange[]): boolean {
    const missing = this.#missing(ranges);
    return !!missing && (missing.edits.length > 0 || missing.lost.length > 0 || missing.none);
  }

  /** Makes it fit. If that fails half way, the same call does all of it again, which does no harm. */
  async follow(ranges: readonly CleanupRange[]): Promise<void> {
    const missing = this.#missing(ranges);
    if (!missing) return;
    for (const { start_ms, end_ms } of missing.lost) await this.#engine.restoreSegment(this.#id, start_ms, end_ms);
    for (const edit of missing.edits) {
      await this.#engine.editVocal(this.#id, edit);
      if (edit.op === 'create' || edit.op === 'delete') {
        // Nothing is silenced in the new file yet
        this.#exist = edit.op === 'create';
        this.#ranges = [];
        this.#touched = true;
      }
    }
    if (missing.edits.length || missing.lost.length || missing.none) this.#touched = true;
    this.#ranges = ranges;
  }
}
