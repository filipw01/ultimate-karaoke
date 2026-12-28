/** What was sung, per lane. It changes with the ticks only; a frame reads it. */
import { endBeatOf, isRap, isScorable } from './core.ts';
import type { Note, NoteTrack } from './core.ts';
import type { LaneInfo, PhraseMessage } from './messages.ts';

interface SungBeat { readonly correct: boolean; readonly rowPitch: number }

/** Beats in a row, all right or all wrong on the same row. */
export interface Segment {
  readonly from: number;
  readonly to: number;
  readonly correct: boolean;
  readonly rowPitch: number;
}

export interface SungNote {
  readonly segments: readonly Segment[];
  /** Every beat right. */
  readonly perfect: boolean;
  /** Display time since when half of it is right, and when a rap note was first hit. `null`: not (yet). */
  readonly correctSinceSec: number | null;
  readonly hitAtSec: number | null;
}

export interface SungLane {
  readonly info: LaneInfo;
  readonly track: NoteTrack;
  readonly notesAt: ReadonlyMap<number, readonly Note[]>;
  readonly beats: Map<number, SungBeat>;
  readonly notes: Map<Note, SungNote>;
  /** The last phrase that was good enough for a word. */
  rated: PhraseMessage | null;
  score: number;
  level: number;
  /** A phone that sends nothing just now. */
  silent: boolean;
}

export function createLane(info: LaneInfo, track: NoteTrack): SungLane {
  const notesAt = new Map<number, Note[]>();
  for (const note of track.lines.flatMap(l => l.notes)) {
    for (let beat = note.startBeat; beat < endBeatOf(note); beat++) {
      const there = notesAt.get(beat);
      if (there) there.push(note);
      else notesAt.set(beat, [note]);
    }
  }
  return { info, track, notesAt, beats: new Map(), notes: new Map(), rated: null, score: 0, level: 0, silent: false };
}

/** The last word on a beat wins. `atSec`: display time. */
export function singBeat(lane: SungLane, beat: number, correct: boolean, rowPitch: number, atSec: number): void {
  const before = lane.beats.get(beat);
  if (before && before.correct === correct && before.rowPitch === rowPitch) return;
  lane.beats.set(beat, { correct, rowPitch });
  for (const note of lane.notesAt.get(beat) ?? []) lane.notes.set(note, readNote(lane, note, atSec));
}

function readNote(lane: SungLane, note: Note, atSec: number): SungNote {
  const before = lane.notes.get(note);
  const segments: Segment[] = [];
  let right = 0;
  for (let beat = note.startBeat; beat < endBeatOf(note); beat++) {
    const sung = lane.beats.get(beat);
    if (!sung) continue;
    if (sung.correct) right++;
    const last = segments.at(-1);
    const goesOn = last?.to === beat && last.correct === sung.correct
      && (sung.correct || Math.abs(sung.rowPitch - last.rowPitch) < 0.5);
    if (goesOn) segments[segments.length - 1] = { ...last, to: beat + 1 };
    else segments.push({ from: beat, to: beat + 1, correct: sung.correct, rowPitch: sung.rowPitch });
  }
  const scored = isScorable(note);
  return {
    segments,
    perfect: scored && right > 0 && right === note.lengthBeats,
    correctSinceSec: scored && right > 0 && right * 2 >= note.lengthBeats ? before?.correctSinceSec ?? atSec : null,
    hitAtSec: before?.hitAtSec ?? (isRap(note) && right > 0 ? atSec : null),
  };
}

/** The beat being sung now ends at the sung beat, so the fill glides instead of jumping. */
export const segmentEnd = (segment: Segment, sungBeat: number): number =>
  Math.floor(sungBeat) === segment.to - 1 ? Math.max(segment.to - 1, sungBeat) : segment.to;
