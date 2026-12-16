/** Cut, copy and paste. */
import type { ChartNote, NoteBody } from '@uk/chart';
import { change, commit, inOrder, isDuetSong, selectIds, selectedNotes } from './state.ts';
import type { EditorState } from './state.ts';

/** The selected notes to the clipboard; paste mode begins. Cut notes stay in the chart until they are placed. */
function take(state: EditorState, mode: 'cut' | 'copy'): EditorState {
  const notes = selectedNotes(state);
  if (!notes.length) return state;
  const from = notes[0]!.startBeat;
  return change(state, {
    clipboard: {
      mode,
      notes: notes.map(({ startBeat, duration, pitch, syllable, isRap, isGolden, isFreestyle }): NoteBody => ({
        startBeat: startBeat - from, duration, pitch, syllable,
        isRap: !!isRap, isGolden: !!isGolden, isFreestyle: !!isFreestyle,
      })),
      cutIds: new Set(mode === 'cut' ? notes.map(n => n.id) : []),
    },
  });
}

export const cut = (state: EditorState): EditorState => take(state, 'cut');
export const copy = (state: EditorState): EditorState => take(state, 'copy');

/** The clipboard's notes, the first at `beat`, selected. In a duet they are the active singer's. Cut notes are placed
 * once; copied ones again and again, until `cancelPaste`. */
export function paste(state: EditorState, beat: number): EditorState {
  const { clipboard } = state;
  if (!clipboard) return state;
  const singer = isDuetSong(state) ? { singer: state.activeSinger } : {};
  const added = clipboard.notes.map((n, i): ChartNote =>
    ({ ...n, id: state.nextId + i, startBeat: Math.round(beat) + n.startBeat, ...singer }));
  const kept = state.chart.notes.filter(n => !clipboard.cutIds.has(n.id));
  return commit(state, { notes: inOrder([...kept, ...added]) }, {
    nextId: state.nextId + added.length,
    selection: selectIds(added.map(n => n.id), added[0]!.id),
    clipboard: clipboard.mode === 'copy' ? clipboard : null,
  });
}

/** Where Ctrl+V pastes: under the mouse, else at the selected flag, else at the playhead. */
export function pasteBeat(state: EditorState, hoverBeat: number | null, playheadBeat: number): number {
  const { selection } = state;
  const flag = selection.kind === 'flag' ? state.flags.find(f => f.id === selection.id) : undefined;
  return Math.round(hoverBeat ?? flag?.beat ?? playheadBeat);
}

/** Out of paste mode; cut notes stay where they were. */
export function cancelPaste(state: EditorState): EditorState {
  return state.clipboard ? change(state, { clipboard: null }) : state;
}
