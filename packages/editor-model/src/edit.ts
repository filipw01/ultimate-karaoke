/** Changing notes and line breaks. Every command acts on the selection unless it takes an id. */
import { cleanSyllable, isBreak, isDuetChart, isNote, keptOnReplace, sungBy } from '@uk/chart';
import type { ChartBreak, ChartElement, ChartNote, NoteBody, PitchFrame, Singer } from '@uk/chart';
import {
  beatAt, byStart, clamp, commit, endOf, inOrder, isDuetSong, isEditable, msAt, primaryNote, refuse, selectIds, selectedBreak,
  selectedNotes, songBeats,
} from './state.ts';
import type { EditorState } from './state.ts';
import { snapTo } from './timing.ts';

type Change = Partial<Pick<NoteBody, 'startBeat' | 'duration' | 'pitch' | 'syllable' | 'isRap' | 'isGolden' | 'isFreestyle'>>;

/** The notes with some of them changed. */
function withChanges(notes: readonly ChartElement[], changes: ReadonlyMap<number, Change>): ChartElement[] {
  return notes.map(n => {
    const changed = changes.get(n.id);
    return changed && isNote(n) ? { ...n, ...changed } : n;
  });
}

// ──── Moving and resizing ────
// For a drag, keep the state from before it and call the command on that one with the whole distance for each mouse
// movement: the drag is then one undo step, and none if nothing moved.

/** The selected notes by beats and semitones. They stay together and inside the song. */
export function moveNotes(state: EditorState, { beats = 0, pitch = 0 }: { beats?: number; pitch?: number }): EditorState {
  const notes = selectedNotes(state);
  if (!notes.length) return state;
  const { first, last } = songBeats(state);
  // What is already outside isn't pulled in, only kept from going further
  const by = clamp(
    Math.round(beats), Math.min(0, first - Math.min(...notes.map(n => n.startBeat))), Math.max(0, last - Math.max(...notes.map(endOf))),
  );
  if (by === 0 && pitch === 0) return state;
  const changes = new Map(notes.map(n => [n.id, { startBeat: n.startBeat + by, pitch: n.pitch + pitch }]));
  return commit(state, { notes: inOrder(withChanges(state.chart.notes, changes)) });
}

/** One note's left or right edge; the other edge stays. The note keeps at least one beat and stays inside the song. */
export function resizeNote(state: EditorState, edge: 'left' | 'right', beats: number): EditorState {
  const note = primaryNote(state);
  if (!note || selectedNotes(state).length !== 1) return state;
  const { first, last } = songBeats(state);
  const by = Math.round(beats);
  const start = edge === 'left' ? clamp(note.startBeat + by, Math.min(first, note.startBeat), endOf(note) - 1) : note.startBeat;
  const duration = edge === 'left' ? endOf(note) - start : clamp(note.duration + by, 1, Math.max(note.duration, last - start));
  if (start === note.startBeat && duration === note.duration) return state;
  const changes = new Map([[note.id, { startBeat: start, duration }]]);
  return commit(state, { notes: inOrder(withChanges(state.chart.notes, changes)) });
}

/** All selected notes: so many beats long, or each `by` beats longer. As with `resizeNote` they start where they did. */
export function setLength(state: EditorState, length: number | { readonly by: number }): EditorState {
  const { last } = songBeats(state);
  const changes = new Map<number, Change>();
  for (const note of selectedNotes(state)) {
    const wanted = Math.round(typeof length === 'number' ? length : note.duration + length.by);
    const duration = clamp(wanted, 1, Math.max(note.duration, last - note.startBeat));
    if (duration !== note.duration) changes.set(note.id, { duration });
  }
  return changes.size ? commit(state, { notes: withChanges(state.chart.notes, changes) }) : state;
}

/** Two selected notes that touch, and where; null for anything else. */
export function touchingPair(state: EditorState): { left: ChartNote; right: ChartNote; beat: number } | null {
  const [left, right, ...more] = selectedNotes(state);
  if (!left || !right || more.length || endOf(left) !== right.startBeat) return null;
  return { left, right, beat: right.startBeat };
}

/** The boundary between two selected notes that touch; both keep at least one beat. */
export function moveBoundary(state: EditorState, beats: number): EditorState {
  const pair = touchingPair(state);
  if (!pair) return state;
  const { left, right } = pair;
  const beat = clamp(pair.beat + Math.round(beats), left.startBeat + 1, endOf(right) - 1);
  if (beat === pair.beat) return state;
  return commit(state, { notes: withChanges(state.chart.notes, new Map([
    [left.id, { duration: beat - left.startBeat }],
    [right.id, { startBeat: beat, duration: endOf(right) - beat }],
  ])) });
}

/** The selected line break, inside the song. */
export function moveBreak(state: EditorState, beats: number): EditorState {
  const line = selectedBreak(state);
  return line ? placeBreak(state, line, line.startBeat + Math.round(beats)) : state;
}

/** The selected line break to the next visible grid line. `step`: their distance (`gridStep`). */
export function nudgeBreak(state: EditorState, direction: 1 | -1, step = 1): EditorState {
  const line = selectedBreak(state);
  return line ? placeBreak(state, line, snapTo(line.startBeat + direction * step, step)) : state;
}

function placeBreak(state: EditorState, line: ChartBreak, beat: number): EditorState {
  const { first, last } = songBeats(state);
  const startBeat = clamp(beat, Math.min(first, line.startBeat), Math.max(last, line.startBeat));
  if (startBeat === line.startBeat) return state;
  // timeMs and endTimeMs were for the old place
  const { timeMs: _, endTimeMs: _2, ...kept } = line;
  const endBeat = line.endBeat != null ? { endBeat: line.endBeat + startBeat - line.startBeat } : {};
  const moved = { ...kept, startBeat, ...endBeat };
  return commit(state, { notes: inOrder(state.chart.notes.map(n => (n.id === line.id ? moved : n))) });
}

// ──── Adding and removing ────

/** Everything selected: notes and line breaks. */
export function deleteNotes(state: EditorState): EditorState {
  const { selection } = state;
  if (selection.kind !== 'notes') return state;
  return commit(state, { notes: state.chart.notes.filter(n => !selection.ids.has(n.id)) });
}

/** A new note, selected. It may overlap others; the chart's check then says so. */
export function insertNote(state: EditorState, { beat, pitch, duration = 4 }: { beat: number; pitch: number; duration?: number }): EditorState {
  const id = state.nextId;
  const startBeat = Math.round(beat);
  const note: ChartNote = {
    id, startBeat, duration, pitch, syllable: 'word ', isRap: false, isGolden: false, isFreestyle: false,
    confidence: 1, original: { startBeat, duration, pitch },
  };
  return commit(state, { notes: inOrder([...state.chart.notes, note]) }, { nextId: id + 1, selection: selectIds([id]) });
}

/** A new line break, selected. */
export function insertBreak(state: EditorState, beat: number): EditorState {
  const id = state.nextId;
  const line: ChartBreak = { id, type: 'break', startBeat: Math.round(beat), endBeat: null };
  return commit(state, { notes: inOrder([...state.chart.notes, line]) }, { nextId: id + 1, selection: selectIds([id]) });
}

/** The note "insert from the vocal trace" makes at a place: the whole stretch of the trace with one pitch. null if the
 * trace isn't there. `frames` in song order, `step` as in `nudgeBreak`; `pause`: so many beats
 * without a voice end the stretch. */
export function noteFromTrace(
  frames: readonly PitchFrame[], place: { beat: number; pitch: number }, step = 1, pause = Infinity,
): { beat: number; pitch: number; duration: number } | null {
  let nearest = -1;
  let least = Infinity;
  for (const [i, frame] of frames.entries()) {
    const beats = Math.abs(frame.beat - place.beat);
    const semitones = Math.abs(frame.pitch - place.pitch);
    const distance = beats + semitones * 0.5;
    if (beats <= 2 && semitones <= 1.5 && distance < least) [nearest, least] = [i, distance];
  }
  const pitch = frames[nearest]?.pitch;
  if (pitch === undefined) return null;
  let start = nearest;
  let end = nearest;
  const goesOn = (i: number) => frames[i]?.pitch === pitch && frames[i + 1]?.pitch === pitch && frames[i + 1]!.beat - frames[i]!.beat <= pause;
  while (goesOn(start - 1)) start--;
  while (goesOn(end)) end++;
  const beat = snapTo(frames[start]!.beat, step);
  return { beat, pitch, duration: Math.max(1, snapTo(frames[end]!.beat + 0.3, step) - beat) };
}

/** One note in two, at a beat inside it or in the middle. The right part, selected then, holds the syllable ("~") and gets
 * the word's space. */
export function splitNote(state: EditorState, atBeat?: number): EditorState {
  const note = primaryNote(state);
  if (!note || note.duration < 2) return state;
  const leftDuration = atBeat === undefined ? Math.floor(note.duration / 2)
    : clamp(Math.round(atBeat - note.startBeat), 1, note.duration - 1);
  return splitAt(state, note, [
    { startBeat: note.startBeat, duration: leftDuration, pitch: note.pitch },
    { startBeat: note.startBeat + leftDuration, duration: note.duration - leftDuration, pitch: note.pitch },
  ], 1);
}

type Part = Required<NoteBody>['original'];

/** The note as several; the first keeps its id and text. */
function splitAt(state: EditorState, note: ChartNote, parts: readonly Part[], selected: number): EditorState {
  const endsWord = note.syllable.endsWith(' ');
  const pieces = parts.map((part, i): ChartNote => ({
    ...note, ...part,
    id: i === 0 ? note.id : state.nextId + i - 1,
    syllable: i === 0 ? note.syllable.trimEnd() : i === parts.length - 1 && endsWord ? '~ ' : '~',
    original: { ...part },
  }));
  return commit(state, { notes: inOrder(state.chart.notes.flatMap(n => (n.id === note.id ? pieces : [n]))) }, {
    nextId: state.nextId + parts.length - 1, selection: selectIds([pieces[selected]!.id]),
  });
}

/** The note as one note per pitch, as the engine's vibrato suggestion has it (seconds in the song). */
export function splitByPitch(
  state: EditorState, segments: readonly { end_sec: number; pitch: number }[],
): EditorState {
  const note = primaryNote(state);
  if (!note || segments.length < 2) return state;
  if (note.duration < 2) return refuse(state, { code: 'noteTooShort' });
  const used = segments.slice(0, note.duration);
  const parts: Part[] = [];
  let startBeat = note.startBeat;
  for (const [i, segment] of used.entries()) {
    const beatsLeft = used.length - 1 - i; // each following part needs one
    const end = beatsLeft === 0 ? endOf(note)
      : clamp(Math.round(beatAt(state, segment.end_sec * 1000)), startBeat + 1, endOf(note) - beatsLeft);
    parts.push({ startBeat, duration: end - startBeat, pitch: Math.round(segment.pitch) });
    startBeat = end;
  }
  return splitAt(state, note, parts, 0);
}

/** The note before (-1) or after (1) that a merge would join: the next one in the song with the same singer. */
export function mergePartner(state: EditorState, direction: 1 | -1): ChartNote | null {
  const note = primaryNote(state);
  if (!note) return null;
  const line = state.chart.notes.filter(isNote).filter(n => n.singer === note.singer).sort(byStart);
  return line[line.findIndex(n => n.id === note.id) + direction] ?? null;
}

/** The note joined with the next (1) or previous (-1) one. The left one stays: its pitch and type, both texts. A line
 * break between them stays as well; the chart's check then shows it. */
export function mergeNote(state: EditorState, direction: 1 | -1): EditorState {
  const note = primaryNote(state);
  const partner = mergePartner(state, direction);
  if (!note || !partner) return state;
  const [left, right] = direction === 1 ? [note, partner] : [partner, note];
  const merged = {
    duration: Math.max(endOf(left), endOf(right)) - left.startBeat,
    syllable: left.syllable.trimEnd() + right.syllable.trimStart(),
  };
  return commit(state, { notes: withChanges(state.chart.notes.filter(n => n.id !== right.id), new Map([[left.id, merged]])) }, {
    selection: selectIds([left.id]),
  });
}

// ──── Type and text ────

export type NoteType = 'normal' | 'golden' | 'rap' | 'goldenRap' | 'freestyle';

const TYPE_FLAGS: Readonly<Record<NoteType, Required<Pick<NoteBody, 'isRap' | 'isGolden' | 'isFreestyle'>>>> = {
  normal: { isRap: false, isGolden: false, isFreestyle: false },
  golden: { isRap: false, isGolden: true, isFreestyle: false },
  rap: { isRap: true, isGolden: false, isFreestyle: false },
  goldenRap: { isRap: true, isGolden: true, isFreestyle: false },
  freestyle: { isRap: false, isGolden: false, isFreestyle: true },
};

export function noteTypeOf(note: NoteBody): NoteType {
  if (note.isRap) return note.isGolden ? 'goldenRap' : 'rap';
  return note.isGolden ? 'golden' : note.isFreestyle ? 'freestyle' : 'normal';
}

/** All selected notes. */
export function setNoteType(state: EditorState, type: NoteType): EditorState {
  const notes = selectedNotes(state).filter(n => noteTypeOf(n) !== type);
  if (!notes.length) return state;
  return commit(state, { notes: withChanges(state.chart.notes, new Map(notes.map(n => [n.id, TYPE_FLAGS[type]]))) });
}

/** The note's text while it is typed. All of it is one undo step, until the menu closes (`endTyping`) or another command
 * runs. */
export function setText(state: EditorState, text: string): EditorState {
  const note = primaryNote(state);
  const syllable = cleanSyllable(text);
  if (!note || syllable === note.syllable) return state;
  const next = commit(state, { notes: withChanges(state.chart.notes, new Map([[note.id, { syllable }]])) }, { typing: note.id });
  return state.typing === note.id ? { ...next, history: state.history } : next;
}

export function endTyping(state: EditorState): EditorState {
  return state.typing === null ? state : { ...state, typing: null };
}

/** Whether a word ends with the note: the space after its text. */
export function setWordEnd(state: EditorState, ends: boolean): EditorState {
  const note = primaryNote(state);
  if (!note || note.syllable.endsWith(' ') === ends) return state;
  const syllable = ends ? `${note.syllable} ` : note.syllable.trimEnd();
  return commit(state, { notes: withChanges(state.chart.notes, new Map([[note.id, { syllable }]])) });
}

/** "~": the note goes on with the syllable before it. */
export const isHeld = (note: ChartNote): boolean => /^~*$/.test(note.syllable.trim());

/** What the user writes on a note: its text without the spaces around it, which say where words end. */
export const lyricOf = (note: ChartNote): string => note.syllable.trim();

/**
 * The text written on one note, as one undo step. Where a word ended, it still ends. A space typed at the end ends it too, behind the
 * notes that hold the syllable. Nothing typed: the note holds the syllable before it.
 */
export function setLyric(state: EditorState, id: number, text: string): EditorState {
  const note = state.chart.notes.filter(isNote).find(n => n.id === id);
  if (!note || !isEditable(state, note)) return state;
  const typed = cleanSyllable(text);
  const words = typed.trim() || '~';
  const texts = new Map<number, { syllable: string }>();
  const write = (n: ChartNote, syllable: string) => syllable !== n.syllable && texts.set(n.id, { syllable });
  const [, before = '', after = ''] = /^(\s*).*?(\s*)$/.exec(note.syllable) ?? [];
  const line = sungAlong(state);
  let last = note;
  for (const next of line.slice(line.findIndex(n => n.id === id) + 1)) {
    if (!isHeld(next)) break;
    last = next;
  }
  const ends = /\S $/.test(typed);
  // An old chart can have all its spaces in front
  write(note, `${before}${words}${after || (ends && last === note ? ' ' : '')}`);
  if (ends && last !== note && !after && !last.syllable.endsWith(' ')) write(last, `${last.syllable} `);
  return texts.size ? commit(state, { notes: withChanges(state.chart.notes, texts) }) : state;
}

/** The note with the next (1) or previous (-1) syllable of the same singer; notes that only hold one are passed over. */
export function nextLyric(state: EditorState, id: number, direction: 1 | -1): ChartNote | null {
  const line = sungAlong(state);
  const from = line.findIndex(n => n.id === id);
  if (from === -1) return null;
  return (direction === 1 ? line.slice(from + 1).find(n => !isHeld(n)) : line.slice(0, from).findLast(n => !isHeld(n))) ?? null;
}

/** The notes of the singer who is edited, in song order. */
const sungAlong = (state: EditorState): ChartNote[] =>
  state.chart.notes.filter(isNote).filter(n => isEditable(state, n)).sort(byStart);

/** The "Fix" button: a space before a syllable (the old style) goes behind the one before it. No word boundary is added
 * or lost. In a duet the syllable before is the same singer's. */
export function fixSpaces(state: EditorState): EditorState {
  const texts = new Map<number, string>();
  const textOf = (n: ChartNote) => texts.get(n.id) ?? n.syllable;
  const notes = state.chart.notes.filter(isNote);
  const singers: (Singer | null)[] = isDuetSong(state) ? [1, 2] : [null];
  for (const singer of singers) {
    const line = notes.filter(n => singer === null || sungBy(n, singer));
    for (const [i, note] of line.entries()) {
      const before = line[i - 1];
      if (note.syllable.startsWith(' ') && before && !textOf(before).endsWith(' ')) texts.set(before.id, `${textOf(before)} `);
      if (textOf(note).startsWith(' ')) texts.set(note.id, textOf(note).trimStart());
    }
  }
  const count = notes.filter(n => n.syllable.startsWith(' ')).length;
  if (!count) return refuse(state, { code: 'spacesFixed', count });
  const changes = new Map([...texts].map(([id, syllable]) => [id, { syllable }]));
  return commit(state, { notes: withChanges(state.chart.notes, changes) }, { notice: { code: 'spacesFixed', count } });
}

// ──── Notes from the engine ────

/** What `/segment-generate` returns. */
export interface GeneratedPart {
  notes: readonly (Omit<ChartNote, 'id' | 'singer'> | Omit<ChartBreak, 'id' | 'singer'>)[];
  /** Seconds in the song, one per note. */
  syllable_timings: readonly { start?: number; end?: number }[];
}

/** The notes and line breaks of a range replaced by generated ones; in a duet only the active singer's. */
export function replaceRange(state: EditorState, range: { startMs: number; endMs: number }, part: GeneratedPart): EditorState {
  if (!part.notes.length) return refuse(state, { code: 'noNotes' });
  const from = beatAt(state, range.startMs);
  const to = beatAt(state, range.endMs);

  // The engine's beats are on the grid it has saved; its seconds are right on any grid
  const useTimings = part.syllable_timings.length >= part.notes.filter(isNote).length;
  let sung = 0;
  let added = part.notes.map((n): ChartElement => {
    const id = 0; // set below
    if (isBreak(n)) return { ...n, id };
    const { start = NaN, end = NaN } = part.syllable_timings[sung++] ?? {};
    if (!useTimings || !(end > start)) return { ...n, id };
    const startBeat = Math.round(beatAt(state, start * 1000));
    const duration = Math.max(1, Math.round(beatAt(state, end * 1000)) - startBeat);
    return { ...n, id, startBeat, duration, original: { startBeat, duration, pitch: n.pitch } };
  });

  // All of it beside the range: moved to its start
  const endBeat = (n: ChartElement) => (isBreak(n) ? n.endBeat ?? n.startBeat + 1 : endOf(n));
  const firstBeat = Math.min(...added.map(n => n.startBeat));
  if (firstBeat >= to || Math.max(...added.map(endBeat)) <= from) {
    const by = Math.round(from - firstBeat);
    added = added.map(n => (isBreak(n)
      ? { ...n, startBeat: n.startBeat + by, ...(n.endBeat != null ? { endBeat: n.endBeat + by } : {}) }
      : { ...n, startBeat: n.startBeat + by }));
  }

  const duet = isDuetChart(state.chart.notes);
  const kept = keptOnReplace(state.chart.notes, n => endBeat(n) > from && n.startBeat < to, state.activeSinger);
  added = added.map((n, i) => ({ ...n, id: state.nextId + i, ...(duet && isNote(n) ? { singer: state.activeSinger } : {}) }));
  const notes = added.filter(isNote);
  return commit(state, { notes: inOrder([...kept, ...added]) }, {
    nextId: state.nextId + added.length,
    selection: selectIds([(notes[0] ?? added[0]!).id]),
    notice: { code: 'generated', count: notes.length },
  });
}

/** A note's length in seconds, for playing its pitch. */
export function secondsOf(state: EditorState, note: ChartNote): number {
  return (msAt(state, endOf(note)) - msAt(state, note.startBeat)) / 1000;
}
