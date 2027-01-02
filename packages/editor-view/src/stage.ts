/** What the canvas shows and what the pointer does to it. The app keeps one `Stage` and replaces it by what the functions return. */
import { beatAt, downbeatBeat } from '@uk/editor-model';
import type { EditorState, KeyContext, Selection } from '@uk/editor-model';
import { stepOf, visibleBeats, xToBeat, yToPitch } from './viewport.ts';
import type { Point, Viewport } from './viewport.ts';

/** What is being dragged. `before`: the chart before the drag, `beat`: where the pointer went down. */
export type Gesture =
  | Drag & { readonly kind: 'notes'; readonly id: number; readonly pitch: number; readonly tone: number }
  | Drag & { readonly kind: 'resize'; readonly edge: 'left' | 'right' }
  | Drag & { readonly kind: 'boundary' | 'break' }
  | Drag & { readonly kind: 'flag'; readonly id: number }
  | Drag & { readonly kind: 'cleanup'; readonly id: number; readonly part: 'range' | 'start' | 'end' }
  | Drag & { readonly kind: 'loopEdge'; readonly edge: 'start' | 'end' }
  | Drag & { readonly kind: 'loop' | 'playhead' }
  /** `by`: beats the markers were dragged, with a fraction. */
  | Drag & { readonly kind: 'downbeat'; readonly by: number }
  /** The rubber band. */
  | Drag & { readonly kind: 'box'; readonly pitch: number }
  /** A place of the vocal trace is held: its pitch sounds. */
  | Drag & { readonly kind: 'tone' };

interface Drag {
  readonly before: EditorState;
  readonly start: Point;
  readonly beat: number;
  /** Whether the pointer moved enough to be a drag and not a click. */
  readonly moved: boolean;
  /** Where what is dragged snaps to, in beats, and where it does right now. */
  readonly marks: readonly number[];
  readonly snapped: number | null;
  /** The press was made with Alt: without a drag it only moves the playhead, and this stays selected. */
  readonly selection: Selection | null;
}

export interface Stage {
  readonly editor: EditorState;
  readonly view: Viewport;
  readonly gesture: Gesture | null;
  /** Where the pointer is; null outside the canvas. */
  readonly pointer: Point | null;
  /** The blade: a press on a note splits it. */
  readonly blade: boolean;
  /** What is dragged snaps to what is near. */
  readonly snapping: boolean;
}

/** What the app's audio says. The view has no clock of its own. */
export interface Playback {
  readonly playheadMs: number;
  readonly playing: boolean;
  /** The metronome is on: its measures are drawn stronger and can be dragged. */
  readonly metronome: boolean;
}

export const createStage = (editor: EditorState, view: Viewport): Stage => 
  ({ editor, view, gesture: null, pointer: null, blade: false, snapping: true });

export const playheadBeat = ({ editor }: Stage, { playheadMs }: Playback): number => beatAt(editor, playheadMs);

/**
 * A change that isn't the pointer's while something may be dragged, as `markSaved` when the engine answers. It is also made
 * in the chart from before the drag, so the drag doesn't undo it.
 */
export function changeEditor(stage: Stage, update: (editor: EditorState) => EditorState): Stage {
  const { gesture } = stage;
  return { ...stage, editor: update(stage.editor), gesture: gesture && { ...gesture, before: update(gesture.before) } };
}

/** Whether the downbeat markers are shown: with grid alignment, and while the metronome is on with a downbeat set. */
export const markersShown = ({ editor }: Stage, { metronome }: Playback): boolean =>
  editor.aligning || (metronome && editor.chart.metronome.anchorBeat !== null);

/** A beat that starts a measure, with what is dragged right now. */
export function shownDownbeat({ editor, gesture }: Stage): number {
  const { chart } = editor;
  const exact = chart.metronome.anchorBeat === null && chart.downbeatOffsetMs !== null ? beatAt(editor, chart.downbeatOffsetMs)
    : downbeatBeat(chart);
  return exact + (gesture?.kind === 'downbeat' ? gesture.by : 0);
}

/** Inside the song. */
export function insideSong(editor: EditorState, ms: number): number {
  const { songDurationSec } = editor;
  return Math.max(0, songDurationSec > 0 ? Math.min(songDurationSec * 1000, ms) : ms);
}

/** What the model's `runKey` needs. */
export function keyContext(stage: Stage, playback: Playback): KeyContext {
  const { editor, view, pointer } = stage;
  const inside = pointer && pointer.x >= 0 && pointer.x <= view.width && pointer.y >= 0 && pointer.y <= view.height;
  return {
    playheadBeat: playheadBeat(stage, playback),
    hover: inside ? { beat: Math.round(xToBeat(view, pointer.x)), pitch: Math.round(yToPitch(view, pointer.y)) } : null,
    step: stepOf(editor, view),
    visible: visibleBeats(view),
  };
}
