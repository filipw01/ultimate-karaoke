/** Selecting. At one time either notes (or a line break), a flag or a cleanup range are selected. */
import { BOTH, isBreak, isNote, notesOf, other, sungBy } from '@uk/chart';
import type { ChartNote, Singer } from '@uk/chart';
import {
  NOTHING, byStart, change, endOf, isDuetSong, isEditable, primaryNote, selectIds, selectedNotes,
} from './state.ts';
import type { EditorState, Selection } from './state.ts';

const select = (state: EditorState, selection: Selection): EditorState => change(state, { selection });

const isSelected = (state: EditorState, id: number): boolean =>
  state.selection.kind === 'notes' && state.selection.ids.has(id);

/** The notes the user can click, in song order. */
const editableNotes = (state: EditorState): ChartNote[] =>
  state.chart.notes.filter(isNote).filter(n => isEditable(state, n)).sort(byStart);

/** A click on a note or a line break: only this one. */
export function selectNote(state: EditorState, id: number): EditorState {
  return select(state, selectIds([id]));
}

/** The mouse button goes down on a note (or the menu opens on it): a group it belongs to stays selected, so it can be
 * dragged. When the button comes up without a drag, `selectNote` leaves only this one. */
export function pressNote(state: EditorState, id: number): EditorState {
  if (state.selection.kind !== 'notes' || !state.selection.ids.has(id)) return selectNote(state, id);
  return select(state, selectIds(state.selection.ids, id));
}

/** The menu opens on an empty place: one selected note is dropped, a group stays. */
export function pressEmpty(state: EditorState): EditorState {
  if (state.selection.kind === 'none') return state;
  return state.selection.kind === 'notes' && state.selection.ids.size > 1 ? state : clearSelection(state);
}

/** Ctrl+click: the note into or out of the selection. A line break is selected alone. */
export function toggleNote(state: EditorState, id: number): EditorState {
  const element = state.chart.notes.find(n => n.id === id);
  if (!element) return state;
  if (isBreak(element) || state.selection.kind !== 'notes') return selectNote(state, id);
  const ids = new Set(state.selection.ids);
  if (!ids.delete(id)) ids.add(id);
  return select(state, selectIds(ids, ids.has(id) ? id : state.selection.primary));
}

/** The rubber band: the notes it touches join the selection. A note is half a row high on both sides of its pitch, so give
 * the band's edges as fractions of a pitch. */
export function selectBox(
  state: EditorState, box: { fromBeat: number; toBeat: number; fromPitch: number; toPitch: number },
): EditorState {
  const [left, right] = [Math.min(box.fromBeat, box.toBeat), Math.max(box.fromBeat, box.toBeat)];
  const [low, high] = [Math.min(box.fromPitch, box.toPitch), Math.max(box.fromPitch, box.toPitch)];
  const touched = editableNotes(state).filter(n =>
    endOf(n) >= left && n.startBeat <= right && n.pitch + 0.5 >= low && n.pitch - 0.5 <= high);
  if (!touched.length) return state;
  const before = state.selection.kind === 'notes' ? state.selection.ids : [];
  return select(state, selectIds([...before, ...touched.map(n => n.id)]));
}

/** Whose notes "select all" takes in a duet. */
export interface WhoseNotes {
  active: boolean;
  other: boolean;
  /** Sung by both. */
  linked: boolean;
}

/** Every note. In a duet the user says whose; the other singer's are then selected too, though a click can't. */
export function selectAll(state: EditorState, whose: WhoseNotes = { active: true, other: false, linked: false }): EditorState {
  const { activeSinger } = state;
  const duet = isDuetSong(state);
  const wanted = state.chart.notes.filter(isNote).filter(n => !duet
    || (whose.active && n.singer === activeSinger) || (whose.other && n.singer === other(activeSinger))
    || (whose.linked && n.singer === BOTH));
  return select(state, selectIds(wanted.map(n => n.id)));
}

/** All notes a singer sings, the linked ones too. */
export function selectSinger(state: EditorState, singer: Singer): EditorState {
  return select(state, selectIds(notesOf(state.chart.notes, singer)));
}

/** Tab: the next (1) or previous (-1) note, when one note is selected. */
export function selectNext(state: EditorState, direction: 1 | -1): EditorState {
  const current = primaryNote(state);
  if (!current || selectedNotes(state).length !== 1) return state;
  const notes = editableNotes(state);
  const index = notes.findIndex(n => n.id === current.id);
  const next = index === -1 ? undefined : notes[index + direction];
  return next ? selectNote(state, next.id) : state;
}

/** The note touching the selection on the right (1) or left (-1) joins it. */
export function extendSelection(state: EditorState, direction: 1 | -1): EditorState {
  const selected = selectedNotes(state);
  if (!selected.length) return state;
  const edge = direction === 1 ? Math.max(...selected.map(endOf)) : Math.min(...selected.map(n => n.startBeat));
  const next = editableNotes(state).find(n =>
    !isSelected(state, n.id) && (direction === 1 ? n.startBeat : endOf(n)) === edge);
  return next ? select(state, selectIds([...selected.map(n => n.id), next.id])) : state;
}

/** The note sung at the playhead, else the one starting nearest to it. */
export function selectAtPlayhead(state: EditorState, playheadBeat: number): EditorState {
  const notes = editableNotes(state);
  const distance = (n: ChartNote) => Math.abs(n.startBeat - playheadBeat);
  const found = notes.find(n => n.startBeat <= playheadBeat && playheadBeat < endOf(n))
    ?? notes.toSorted((a, b) => distance(a) - distance(b))[0];
  return found ? selectNote(state, found.id) : state;
}

export function selectFlag(state: EditorState, id: number): EditorState {
  return select(state, { kind: 'flag', id });
}

export function selectCleanup(state: EditorState, id: number): EditorState {
  return select(state, { kind: 'cleanup', id });
}

export function clearSelection(state: EditorState): EditorState {
  return state.selection.kind === 'none' ? state : select(state, NOTHING);
}

/** D or the singer's button: the other singer's notes leave the selection. */
export function setActiveSinger(state: EditorState, singer: Singer): EditorState {
  if (singer === state.activeSinger) return state;
  const { selection } = state;
  const kept = selection.kind !== 'notes' ? selection : selectIds(
    state.chart.notes.filter(n => selection.ids.has(n.id) && (n.singer == null || sungBy(n, singer))).map(n => n.id),
    selection.primary,
  );
  return change(state, { activeSinger: singer, selection: kept });
}
