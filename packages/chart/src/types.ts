/** One singer of a duet. */
export type Singer = 1 | 2;

/** Who sings an element of a duet: one singer, or both (in both tracks of the file, one linked element here). */
export type SungBy = Singer | 'both';

/** A sung syllable without its id, as the writer needs it. */
export interface NoteBody {
  /** The editor's string style for the note's kind. `parseUltrastar` sets the `is…` flags instead. */
  type?: 'normal' | 'golden' | 'rap' | 'freestyle';
  startBeat: number;
  duration: number;
  /** As in the file: MIDI numbers (60 = C4) inside the app, 0 = C4 in a downloaded chart. */
  pitch: number;
  /** With its spaces: a trailing one ends the word, a leading one starts a new word. */
  syllable: string;
  isRap?: boolean;
  isGolden?: boolean;
  isFreestyle?: boolean;
  confidence?: number;
  /** Where the note was when it was read or generated. */
  original?: { startBeat: number; duration: number; pitch: number };
  /** Only in a duet. */
  singer?: SungBy;
}

/** A line break without its id. */
export interface BreakBody {
  type: 'break';
  startBeat: number;
  endBeat?: number | null;
  timeMs?: number;
  endTimeMs?: number | null;
  singer?: SungBy;
}

export type ElementBody = NoteBody | BreakBody;

export interface ChartNote extends NoteBody {
  id: number;
}

export interface ChartBreak extends BreakBody {
  id: number;
}

/** The editor's chart is one list of these, in song order. */
export type ChartElement = ChartNote | ChartBreak;

/** The singers' names. */
export interface SingerNames {
  p1: string;
  p2: string;
}

/** A chart's headers: upper-case keys, trimmed values. */
export type ChartHeaders = Record<string, string | undefined>;

/** A header as the editor keeps the ones it has no field for. */
export interface HeaderEntry {
  key: string;
  value: string;
}

export function isBreak<T extends ElementBody>(element: T): element is Extract<T, BreakBody> {
  return element.type === 'break';
}

export function isNote<T extends ElementBody>(element: T): element is Exclude<T, BreakBody> {
  return element.type !== 'break';
}
