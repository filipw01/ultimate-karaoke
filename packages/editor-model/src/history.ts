/** Undo and redo: whole charts, at most 50. Flags, session notes, the loop, START and END aren't part of it. */
import { change, gridOf, onlyExisting } from './state.ts';
import type { Chart, EditorState } from './state.ts';
import { regridMarkers } from './timing.ts';

export function undo(state: EditorState): EditorState {
  const { undo: past, redo } = state.history;
  return past.length ? restore(state, past.at(-1)!, { undo: past.slice(0, -1), redo: [...redo, state.chart] }) : state;
}

export function redo(state: EditorState): EditorState {
  const { undo: past, redo: future } = state.history;
  return future.length ? restore(state, future.at(-1)!, { undo: [...past, state.chart], redo: future.slice(0, -1) }) : state;
}

/** Notes that still exist stay selected. */
function restore(state: EditorState, chart: Chart, history: EditorState['history']): EditorState {
  const selection = state.selection.kind === 'cleanup' ? { kind: 'none' } as const : onlyExisting(state.selection, chart.notes);
  return {
    ...change(state, {
      history, selection, revision: state.revision + 1, ...regridMarkers(state, gridOf(state.chart), gridOf(chart)),
    }),
    chart,
  };
}
