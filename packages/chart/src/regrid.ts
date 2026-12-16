// Notes on a new beat grid after a BPM or GAP change (creator/docs/architecture/recalculation.md): every note and line
// break stays at its moment in the song; only its beat number changes.
import { isBreak, isNote } from './types.ts';
import type { ChartElement } from './types.ts';

/** Beat 0 is at gapMs, one beat is 15000 / bpm ms (Ultrastar BPM is 4× the musical tempo). */
export interface Grid {
  bpm: number;
  gapMs: number;
}

/** A syllable's timing as the engine returns it, kept by the editor besides the notes: one per note, in order. */
export interface RawTiming {
  syllable?: string;
  /** Seconds in the song. */
  start?: number;
  end?: number;
  line_index?: number;
  is_rap?: boolean;
  confidence?: number;
  /** Where the note was on the grid of `syncedBpm` (`syncTimings` sets the three). */
  beatAtBpm?: number;
  durationAtBpm?: number;
  syncedBpm?: number;
}

/** The moment (ms in the song) of `beat` on `grid`. */
export function msOfBeat(beat: number, grid: Grid): number {
  return grid.gapMs + beat * 15000 / grid.bpm;
}

/** The beat (not rounded) at `ms` on `grid`. */
export function beatOfMs(ms: number, grid: Grid): number {
  return (ms - grid.gapMs) * grid.bpm / 15000;
}

/** rawTimings matching the notes as they are now on `grid` (a copy). A timing without a note keeps its values. */
export function syncTimings<T extends RawTiming>(
  rawTimings: readonly T[] | null | undefined, notes: readonly ChartElement[], grid: Grid,
): (T & RawTiming)[] {
  if (!rawTimings?.length) return [];
  const gapSec = grid.gapMs / 1000;
  const sung = notes.filter(isNote);
  return rawTimings.map((timing, i) => {
    const note = sung[i];
    if (!note) return { ...timing };
    return {
      ...timing,
      start: gapSec + (note.startBeat * 15) / grid.bpm,
      end: gapSec + ((note.startBeat + note.duration) * 15) / grid.bpm,
      // The beat position + BPM, so the next BPM change scales directly (one rounding, no drift)
      beatAtBpm: note.startBeat,
      durationAtBpm: note.duration,
      syncedBpm: grid.bpm,
    };
  });
}

/** Notes and breaks moved from grid `from` to grid `to`, each kept at its moment in the song (the editor without
 * rawTimings). `snap` rounds a beat to the editor's grid. Sorted by beat. */
export function regridNotes(
  notes: readonly ChartElement[], from: Grid, to: Grid, snap: (beat: number) => number = Math.round,
): ChartElement[] {
  const toBeat = (ms: number) => snap(Math.round(beatOfMs(ms, to)));
  return notes.map((n): ChartElement => {
    const startBeat = toBeat(msOfBeat(n.startBeat, from));
    if (isBreak(n)) {
      const endBeat = n.endBeat != null ? Math.max(startBeat + 1, toBeat(msOfBeat(n.endBeat, from))) : null;
      return { ...n, startBeat, endBeat };
    }
    // Duration: scale by BPM ratio (GAP doesn't affect duration in beats)
    return { ...n, startBeat, duration: Math.max(1, Math.round(n.duration * to.bpm / from.bpm)) };
  }).sort((a, b) => a.startBeat - b.startBeat);
}

export interface RequantizeOptions {
  /** A BPM change; else only GAP changed. */
  bpmChanged?: boolean;
  isDuet?: boolean;
  /** Pitch per timing, for notes without one. */
  pitchMap?: readonly number[];
  /** Rounds the beat of a line break to the editor's grid, when the notes are rebuilt from the rawTimings. Notes are only
   * rounded to whole beats. */
  snap?: (beat: number) => number;
}

/**
 * The notes on grid `to` after a BPM or GAP change from grid `from`, built from the rawTimings (the editor with
 * rawTimings). Returns { notes, rawTimings }, or null without rawTimings (then `regridNotes` applies).
 *
 * The rawTimings are first brought up to date with the notes as they are on `from`: they used to be updated only after
 * a mouse drag, so notes moved with the keyboard, pasted or changed by a tool jumped back to where they were before.
 *
 * With one timing per note, the notes are rebuilt with new ids: they go to the nearest whole beat, line breaks to the
 * editor's grid (`snap`). A note that would then start inside the one before starts one beat after its end. With more or
 * fewer notes than timings, and in a duet, every element keeps its id and only its beats change, without `snap`.
 * (creator/docs/architecture/recalculation.md says that notes are snapped too; that is true only for `regridNotes`.)
 */
export function requantize<T extends RawTiming>(
  notes: readonly ChartElement[], rawTimings: readonly T[] | null | undefined, from: Grid, to: Grid,
  { bpmChanged = false, isDuet = false, pitchMap = [], snap = Math.round }: RequantizeOptions = {},
): { notes: ChartElement[]; rawTimings: (T & RawTiming)[] } | null {
  if (!rawTimings?.length) return null;
  const timings = syncTimings(rawTimings, notes, from);
  const currentNotes = notes.filter(isNote);

  // If notes have been added/split beyond rawTimings count, we cannot safely rebuild from rawTimings (it would discard
  // user-added notes and misalign syllables). Instead, scale all beat positions directly. A duet always scales:
  // rebuilding would lose the singers and push overlapping singers' notes apart.
  if (currentNotes.length !== timings.length || isDuet) {
    const moved = notes.map((n): ChartElement => {
      if (bpmChanged) {
        // BPM change: GAP stays, so beats scale proportionally
        const scaled = (beat: number) => Math.round(beat * to.bpm / from.bpm);
        const startBeat = scaled(n.startBeat);
        if (isBreak(n)) return { ...n, startBeat, endBeat: n.endBeat == null ? null : scaled(n.endBeat) };
        return { ...n, startBeat, duration: Math.max(1, scaled(n.duration)) };
      }
      // GAP-only change: keep the moments in the song
      const shifted = (beat: number) => Math.round(beatOfMs(msOfBeat(beat, from), to));
      const startBeat = shifted(n.startBeat);
      if (!isBreak(n)) return { ...n, startBeat };
      return { ...n, startBeat, endBeat: n.endBeat == null ? null : Math.max(startBeat + 1, shifted(n.endBeat)) };
    });
    return { notes: moved, rawTimings: syncTimings(timings, moved, to) };
  }

  const gapSec = to.gapMs / 1000;
  const beatToTime = (beat: number) => gapSec + (beat * 15) / to.bpm;
  const timeToBeat = (sec: number) => Math.round(((sec - gapSec) * to.bpm) / 15);
  // Existing breaks keep their moment in the song: anchored on the old grid, mapped into the new one
  const prevGapSec = from.gapMs / 1000;
  const preservedBreaks = notes.filter(isBreak).map(n => ({
    startSec: prevGapSec + (n.startBeat * 15) / from.bpm,
    endSec: n.endBeat == null ? null : prevGapSec + (n.endBeat * 15) / from.bpm,
  }));
  const preserveExistingBreaks = preservedBreaks.length > 0;

  let id = 0;
  let prevLineIndex: number | null = null;
  let lastEndBeat = 0;
  const newNotes: ChartElement[] = [];

  for (const [i, timing] of timings.entries()) {
    // `syncTimings` gave every timing its note's moment; notes and timings are in the same order, one note per timing
    const start = timing.start!;
    const end = timing.end!;
    const edit = currentNotes[i]!;
    const lineIndex = timing.line_index ?? 0;

    // Insert a break between phrases only when there are no existing breaks to preserve
    if (!preserveExistingBreaks && prevLineIndex !== null && lineIndex !== prevLineIndex) {
      const breakStart = lastEndBeat + 2;
      const breakEnd = Math.max(breakStart + 1, timeToBeat(start) - 2);
      newNotes.push({ id: id++, type: 'break', startBeat: breakStart, endBeat: breakEnd,
        timeMs: beatToTime(breakStart) * 1000, endTimeMs: beatToTime(breakEnd) * 1000 });
    }

    // A BPM change scales the stored beat positions (one rounding, no drift); a GAP change uses seconds, so notes
    // stay at their moments in the song
    let startBeat: number;
    let duration: number;
    if (bpmChanged && timing.syncedBpm != null && timing.beatAtBpm != null) {
      startBeat = Math.round(timing.beatAtBpm * to.bpm / timing.syncedBpm);
      duration = Math.max(1, Math.round(timing.durationAtBpm! * to.bpm / timing.syncedBpm));
    } else {
      startBeat = timeToBeat(start);
      duration = Math.max(startBeat + 1, timeToBeat(end)) - startBeat;
    }

    // Prevent overlap with the previous note
    if (startBeat < lastEndBeat && newNotes.some(isNote)) {
      const endBeat = startBeat + duration;
      startBeat = lastEndBeat + 1;
      duration = Math.max(startBeat + 1, endBeat) - startBeat;
    }

    // The user's edits (syllable, pitch, type) stay
    const pitch = edit.pitch ?? pitchMap[i] ?? 60;
    newNotes.push({
      id: id++,
      startBeat,
      duration,
      pitch,
      syllable: edit.syllable ?? timing.syllable,
      isRap: edit.isRap ?? timing.is_rap ?? false,
      isGolden: edit.isGolden || false,
      isFreestyle: edit.isFreestyle || false,
      confidence: timing.confidence ?? 1.0,
      original: { startBeat, duration, pitch },
    });

    lastEndBeat = startBeat + duration;
    prevLineIndex = lineIndex;
  }

  for (const b of preservedBreaks) {
    const startBeat = snap(timeToBeat(b.startSec));
    const endBeat = b.endSec === null ? null : Math.max(startBeat + 1, snap(timeToBeat(b.endSec)));
    newNotes.push({ id: id++, type: 'break', startBeat, endBeat,
      timeMs: b.startSec * 1000, endTimeMs: b.endSec !== null ? b.endSec * 1000 : null });
  }

  const order = (n: ChartElement) => (isBreak(n) ? 0 : 1);
  const sorted = newNotes.sort((a, b) => a.startBeat - b.startBeat || order(a) - order(b) || a.id - b.id);
  return { notes: sorted, rawTimings: syncTimings(timings, sorted, to) };
}
