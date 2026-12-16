/** Two singers: whose a note is. */
import { BOTH, isNote, other } from '@uk/chart';
import * as duet from '@uk/chart';
import type { DuetEdit, ChartElement, Singer, SingerNames, SungBy } from '@uk/chart';
import { commit, isDuetSong, refuse, selectedBreak, selectedNotes } from './state.ts';
import type { EditorState, Notice } from './state.ts';

/** The singers' names, from the headers. */
export const namesOf = (state: EditorState): SingerNames => duet.namesFromHeaders(state.chart.headers);

/** A solo chart as a duet: every note and line break is sung by both, the first singer is edited. */
export function makeDuet(state: EditorState, names: SingerNames): EditorState {
  return commit(state, { notes: duet.makeDuet(state.chart.notes), headers: duet.withNames(state.chart.headers, names) }, {
    activeSinger: 1,
  });
}

export function renameSingers(state: EditorState, names: SingerNames): EditorState {
  const before = namesOf(state);
  if (before.p1 === names.p1 && before.p2 === names.p2) return state;
  return commit(state, { headers: duet.withNames(state.chart.headers, names) });
}

/** A solo chart again: `keep`'s notes and the linked ones; the other singer's are deleted. */
export function makeSolo(state: EditorState, keep: Singer): EditorState {
  if (!isDuetSong(state)) return state;
  return commit(state, {
    notes: duet.unmakeDuet(state.chart.notes, keep), headers: duet.withoutNames(state.chart.headers),
  });
}

/** What the menu offers for the selected notes: all must be one singer's, or all linked. */
export function singerActions(state: EditorState): { moveTo: Singer } | { unlink: true } | null {
  const singers = new Set(selectedNotes(state).map(n => n.singer));
  const [singer] = singers;
  if (singers.size !== 1 || singer == null) return null;
  return singer === BOTH ? { unlink: true } : { moveTo: other(singer) };
}

const selectedIds = (state: EditorState) => new Set(selectedNotes(state).map(n => n.id));

function apply(state: EditorState, edit: DuetEdit<ChartElement>, refusal: Notice): EditorState {
  if (edit.refused) return refuse(state, refusal);
  const changed = edit.notes.some((n, i) => n.singer !== state.chart.notes[i]?.singer);
  return changed ? commit(state, { notes: edit.notes }) : state;
}

/** The selected notes to `singer`. Refused where they already sing. */
export function moveToSinger(state: EditorState, singer: Singer): EditorState {
  return apply(state, duet.moveTo([...state.chart.notes], selectedIds(state), singer), { code: 'singerBusy', singer });
}

/** The selected notes sung by both. Refused where the other singer has notes. */
export function linkSingers(state: EditorState): EditorState {
  const singer = selectedNotes(state).find(n => n.singer != null && n.singer !== BOTH)?.singer;
  if (singer == null || singer === BOTH) return state;
  return apply(state, duet.link([...state.chart.notes], selectedIds(state)), { code: 'singerBusy', singer: other(singer) });
}

/** The selected linked notes as two each, one per singer. The first singer's stays selected. */
export function unlinkSingers(state: EditorState): EditorState {
  if (!selectedNotes(state).some(n => n.singer === BOTH)) return state;
  const { notes, nextId } = duet.unlink(state.chart.notes, selectedIds(state), state.nextId);
  return commit(state, { notes }, { nextId });
}

/** The selected linked notes sung by one singer only. */
export function onlySinger(state: EditorState, singer: Singer): EditorState {
  return apply(state, duet.only(state.chart.notes, selectedIds(state), singer), { code: 'singerBusy', singer });
}

/** Whose the selected line break is. Refused where it would cut a note of a singer it is for. */
export function setBreakSinger(state: EditorState, singer: SungBy): EditorState {
  const line = selectedBreak(state);
  if (!line || !isDuetSong(state)) return state;
  return apply(state, duet.setBreakSinger([...state.chart.notes], line.id, singer), { code: 'breakInsideNote' });
}

/** Notes per singer, for the dialogs. */
export function noteCounts(state: EditorState): { 1: number; 2: number; both: number } {
  const count = (singer: SungBy) => state.chart.notes.filter(isNote).filter(n => n.singer === singer).length;
  return { 1: count(1), 2: count(2), both: count(BOTH) };
}

