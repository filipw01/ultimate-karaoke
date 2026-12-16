/** A lane shows one phrase at a time. Ported from `uk-core`'s `note_lane_geometry`; the shares (0 to 1) become pixels later. */
import { endBeat, endBeatOf, firstNoteBeat, isScorable } from './core.ts';
import type { LyricLine, Note, NoteTrack, PlaybackMode } from './core.ts';
import { maskedSyllables } from './words.ts';

export const rowCount = (players: number): number => (players <= 2 ? 16 : 12);

/** The lane is centred on it. */
export function averageUsPitch(line: LyricLine): number {
  const notes = line.notes.filter(isScorable);
  return notes.length ? notes.reduce((sum, n) => sum + n.usPitch, 0) / notes.length : 0;
}

/** 0 = top. A pitch outside the lane moves by octaves until it fits. */
export function pitchToRow(usPitch: number, average: number, rows: number): number {
  const min = Math.floor(average - rows / 2);
  const max = min + rows - 1;
  let pitch = usPitch;
  while (pitch > max) pitch -= 12;
  while (pitch < min) pitch += 12;
  return Math.abs(Math.ceil(rows / 2 + (pitch - average)) - rows) - 1;
}

/** 3.5 and 4.5 become 4, as in C# and Rust's `round_ties_even`. */
export function roundHalfEven(value: number): number {
  const floor = Math.floor(value);
  return value - floor === 0.5 ? floor + (floor % 2 === 0 ? 0 : 1) : Math.round(value);
}

/** A phrase shows this long before its first note, and the lead-in bar shrinks for as long. */
export const LEAD_IN_SEC = 3;
/** A sung pitch still settles for this long after its beat. */
export const PITCH_SETTLE_MS = 100;

/**
 * The phrase to show: the one at `beat`, else the next one, else the last.
 * - `extendBeats`: it stays this long after its end, for what the microphone still delivers, but never into the next one.
 * - `leadInBeats`: a coming phrase shows only this close to its start, and nothing shows after the last one.
 */
export function activeLine(track: NoteTrack, beat: number, extendBeats = 0, leadInBeats?: number): LyricLine | null {
  const { lines } = track;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    const end = endBeat(line);
    const next = lines[i + 1];
    const gap = next ? firstNoteBeat(next) - end : Infinity;
    if (beat < end + Math.min(extendBeats, gap)) return leadInBeats !== undefined && beat < firstNoteBeat(line) - leadInBeats ? null : line;
  }
  return leadInBeats === undefined ? lines.at(-1) ?? null : null;
}

export interface NoteBox {
  readonly note: Note;
  /** Shares of the lane's width. */
  readonly x: number;
  readonly width: number;
  readonly row: number;
  /** The text inside, '' for none, and its width in pixels. */
  readonly label: string;
  readonly labelWidth: number;
}

/** A phrase laid out for a lane. Made once when the phrase appears. */
export interface LanePage {
  readonly line: LyricLine;
  readonly rows: number;
  readonly mode: PlaybackMode;
  readonly average: number;
  readonly startBeat: number;
  readonly beats: number;
  readonly boxes: readonly NoteBox[];
}

export function layOutPage(line: LyricLine, rows: number, mode: PlaybackMode, widthOf: (text: string) => number): LanePage {
  const average = averageUsPitch(line);
  const startBeat = firstNoteBeat(line);
  const beats = Math.max(1, endBeat(line) - startBeat);
  const syllables = maskedSyllables(line, mode);
  const boxes = line.notes.map((note, i): NoteBox => {
    const label = mode !== 'NoLyrics' && note.lengthBeats >= 2 ? syllables[i]!.trim() : '';
    return {
      note, label, labelWidth: label ? widthOf(label) : 0, row: pitchToRow(note.usPitch, average, rows),
      x: (note.startBeat - startBeat) / beats, width: (endBeatOf(note) - note.startBeat) / beats,
    };
  });
  return { line, rows, mode, average, startBeat, beats, boxes };
}

/** Where a beat is in the page, as a share of the lane's width. */
export const shareAt = (page: LanePage, beat: number): number => (beat - page.startBeat) / page.beats;
