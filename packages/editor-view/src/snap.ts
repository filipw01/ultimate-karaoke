/** What is dragged snaps to what is near: notes, line breaks, flags, the loop or the marked range, and the playhead. */
import { isBreak, isNote } from '@uk/chart';
import { beatAt, endOf, primaryNote, rangeBeats, selectedBreak, touchingPair } from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import { playheadBeat } from './stage.ts';
import type { Gesture, Playback, Stage } from './stage.ts';
import type { Viewport } from './viewport.ts';

/** How near, in pixels. */
export const SNAP_PX = 7;
/** Beats: places that come from ms are never quite the same. */
const SAME = 1e-3;

type Dragged = Gesture extends infer G ? G extends Gesture ? Pick<G, Extract<keyof G, 'kind' | 'id' | 'edge' | 'part' | 'beat'>> : never : never;

/** The beats of what is dragged that can snap. */
function edgesOf(editor: EditorState, gesture: Dragged): number[] {
  switch (gesture.kind) {
    case 'notes': {
      const note = editor.chart.notes.filter(isNote).find(n => n.id === gesture.id);
      return note ? [note.startBeat, endOf(note)] : [];
    }
    case 'resize': {
      const note = primaryNote(editor);
      return note ? [gesture.edge === 'left' ? note.startBeat : endOf(note)] : [];
    }
    case 'boundary': return [touchingPair(editor)?.beat ?? []].flat();
    case 'break': return [selectedBreak(editor)?.startBeat ?? []].flat();
    case 'flag': return editor.flags.filter(f => f.id === gesture.id).map(f => f.beat);
    case 'loopEdge': return [(editor.loop ?? rangeBeats(editor))?.[gesture.edge === 'start' ? 'startBeat' : 'endBeat'] ?? []].flat();
    case 'cleanup': return editor.chart.cleanup.filter(r => r.id === gesture.id).flatMap(({ startMs, endMs }) => [
      ...(gesture.part === 'end' ? [] : [beatAt(editor, startMs)]), ...(gesture.part === 'start' ? [] : [beatAt(editor, endMs)]),
    ]);
    // The end that is drawn out, and the playhead, are where the pointer is
    case 'loop': case 'playhead': return [gesture.beat];
    case 'downbeat': case 'box': case 'tone': return [];
  }
}

/** Where it can snap to: everything that isn't dragged along. Found once, when the drag begins. */
export function marksFor(stage: Stage, playback: Playback, editor: EditorState, gesture: Dragged): number[] {
  const { kind } = gesture;
  if (kind === 'downbeat' || kind === 'box' || kind === 'tone') return [];
  const { selection, chart, flags, loop, range } = editor;
  const marked = loop ? [loop.startBeat, loop.endBeat] : [range?.inBeat, range?.outBeat].filter(beat => beat != null);
  const along = (id: number) => (kind === 'notes' || kind === 'resize' || kind === 'boundary' || kind === 'break')
    && selection.kind === 'notes' && selection.ids.has(id);
  const marks = [
    ...chart.notes.filter(n => !along(n.id)).flatMap(n => (isBreak(n) ? [n.startBeat] : [n.startBeat, endOf(n)])),
    ...flags.filter(f => !(kind === 'flag' && f.id === gesture.id)).map(f => f.beat),
    ...(kind !== 'loop' && kind !== 'loopEdge' ? marked : []),
    ...(kind !== 'playhead' && !playback.playing && playback.playheadMs > 0 ? [playheadBeat(stage, playback)] : []),
  ];
  // Cleanup ranges and the playhead can be anywhere, the others only on whole beats
  return [...new Set(inBeats(kind) ? marks.map(Math.round) : marks)];
}

const inBeats = (kind: Gesture['kind']): boolean => kind !== 'cleanup' && kind !== 'playhead';

/** `beats` the pointer moved, or as many as bring an edge to the nearest mark within reach. */
export function snapBy(gesture: Gesture, beats: number, view: Viewport): number {
  const edges = edgesOf(gesture.before, gesture);
  // Near enough to be rounded there is snapping as well
  let least = Math.max(SNAP_PX / view.zoom, inBeats(gesture.kind) ? 0.5 : 0);
  let by = beats;
  for (const mark of gesture.marks) {
    for (const edge of edges) {
      const distance = Math.abs(edge + beats - mark);
      if (distance < least) [least, by] = [distance, mark - edge];
    }
  }
  return by;
}

/** The mark an edge is on after the move; null if something kept it from getting there. The playhead shows by itself. */
export function markUnder(editor: EditorState, gesture: Gesture): number | null {
  if (gesture.kind === 'playhead') return null;
  const edges = gesture.kind === 'loop' && editor.loop ? [editor.loop.startBeat, editor.loop.endBeat] : edgesOf(editor, gesture);
  return gesture.marks.find(mark => edges.some(edge => Math.abs(edge - mark) < SAME)) ?? null;
}
