/** The edited vocals: a file of the engine that has to fit the silenced ranges. */
import { audioEdits, lostRecordings } from '@uk/editor-model';
import type { CleanupRange } from '@uk/editor-model';
import type { AudioType, EditorData } from '@uk/engine-client';
import type { SongRange, Source } from './audio.ts';
import type { EditorEngine } from './engine.ts';

/** A passage sung again. */
export interface Take extends SongRange {
  readonly sound: Blob;
  /** The song's while it was sung: the recording is as much longer. */
  readonly speed: number;
}

const ROUNDING_MS = 1;
const covers = (take: Take, range: CleanupRange): boolean => range.startMs >= take.startMs - ROUNDING_MS && range.endMs <= take.endMs + ROUNDING_MS;

export class EditedVocals {
  readonly #id: string;
  readonly #engine: Pick<EditorEngine, 'editVocal' | 'restoreSegment'>;
  readonly #data: EditorData;
  /** The ranges the file was made for. */
  #ranges: readonly CleanupRange[];
  #exist: boolean;
  #touched = false;
  /** Those of this session, the newest first: undo and redo bring them back. */
  readonly #takes: Take[] = [];
  /** Not in the file yet. */
  readonly #unwritten = new Set<Take>();

  constructor(id: string, engine: Pick<EditorEngine, 'editVocal' | 'restoreSegment'>, data: EditorData, ranges: readonly CleanupRange[]) {
    this.#id = id;
    this.#engine = engine;
    this.#data = data;
    this.#ranges = ranges;
    this.#exist = data.has_edited_vocal;
  }

  keep(take: Take): void {
    const same = this.#takes.findIndex(t => t.startMs === take.startMs && t.endMs === take.endMs);
    if (same >= 0) this.#unwritten.delete(this.#takes.splice(same, 1)[0]!);
    this.#takes.unshift(take);
    this.#unwritten.add(take);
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
    if (!this.#data.has_vocals || (ranges === this.#ranges && !this.#unwritten.size)) return null;
    const takes = this.#takes.filter(take => ranges.some(range => range.recorded && this.#takes.find(t => covers(t, range)) === take
      && (this.#unwritten.has(take) || !this.#wasRecorded(range))));
    const edits = audioEdits(this.#ranges, ranges, this.#exist);
    return {
      takes, edits: takes.length && !this.#exist && edits[0]?.op !== 'create' ? [{ op: 'create' } as const, ...edits] : edits,
      lost: this.#data.has_original_demucs ? lostRecordings(this.#ranges, ranges) : [],
      none: !ranges.length && this.#edited() !== null,
    };
  }

  #wasRecorded({ startMs, endMs }: CleanupRange): boolean {
    const middle = (startMs + endMs) / 2;
    return this.#ranges.some(range => range.recorded && range.startMs <= middle && range.endMs >= middle);
  }

  /** Whether the file doesn't fit these ranges. */
  behind(ranges: readonly CleanupRange[]): boolean {
    const missing = this.#missing(ranges);
    return !!missing && (missing.takes.length > 0 || missing.edits.length > 0 || missing.lost.length > 0 || missing.none);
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
    // What an older take covers may have been sung again since: the newest is the last one
    for (const take of missing.takes.toReversed()) await this.#write(take, ranges);
    if (missing.takes.length || missing.edits.length || missing.lost.length || missing.none) this.#touched = true;
    this.#ranges = ranges;
  }
  async #write(take: Take, ranges: readonly CleanupRange[]): Promise<void> {
    const { startMs: start_ms, endMs: end_ms, speed: playback_rate, sound: recording } = take;
    await this.#engine.editVocal(this.#id, { op: 'splice', start_ms, end_ms, recording, playback_rate });
    // Of a part that was cut or made smaller since, the rest is silent or as before
    const rest = audioEdits([{ id: 0, startMs: take.startMs, endMs: take.endMs, recorded: true }], ranges.filter(r => r.startMs < end_ms && r.endMs > start_ms), true);
    for (const edit of rest) if ('start_ms' in edit && edit.start_ms < end_ms && edit.end_ms > start_ms) await this.#engine.editVocal(this.#id, edit);
    this.#unwritten.delete(take);
  }
}
