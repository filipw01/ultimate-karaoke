/**
 * The pointer and the wheel. Each function takes the stage and returns the new one; what the app has to do (play from
 * somewhere, sound a pitch, open a menu) comes as `effects`. A drag is one undo step: every movement is worked out anew
 * from the chart before it.
 */
import { isNote } from '@uk/chart';
import {
  alignGrid, beatAt, clamp, clearSelection, moveBoundary, moveBreak, moveCleanup, moveFlag, moveLoopEdge, moveNotes, msAt,
  pressEmpty, pressNote, rangeBeats, resizeNote, scrollRange, selectAtPlayhead, selectBox, selectCleanup, selectFlag, selectNote,
  selectedNotes, setLoop, splitNote, toggleNote,
} from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import { cutAt, hitAt, lyricAt, menuTargetAt, picked, tracedPitchAt } from './hit.ts';
import type { MenuTarget } from './hit.ts';
import { markUnder, marksFor, snapBy } from './snap.ts';
import { insideSong, playheadBeat } from './stage.ts';
import type { Gesture, Playback, Stage } from './stage.ts';
import type { PitchTrack } from './tracks.ts';
import {
  beatToX, noteHeight, rowHeight, scrollAtEdge, scrollBy, settle, xToBeat, yToPitch, zoomTo,
} from './viewport.ts';
import type { Point, Viewport } from './viewport.ts';

// ──── In and out ────

/** A pointer event's place on the canvas and its keys. */
export interface Press extends Point {
  /** 0: the main button. */
  readonly button: number;
  readonly shift: boolean;
  readonly alt: boolean;
  /** Ctrl, on a Mac also Cmd. */
  readonly mod: boolean;
}

export type Effect =
  /** A click: the playhead goes there. */
  | { readonly do: 'seek'; readonly ms: number }
  /** The playhead is dragged: it goes there and a grain of the song sounds. `scrubEnd`: it was let go. */
  | { readonly do: 'scrub'; readonly ms: number }
  | { readonly do: 'scrubEnd' }
  /** A pitch sounds until the next `tone` or `toneEnd`. */
  | { readonly do: 'tone'; readonly pitch: number }
  | { readonly do: 'toneEnd' }
  | { readonly do: 'openMenu'; readonly target: MenuTarget; readonly at: Point };

export interface Reaction {
  readonly stage: Stage;
  readonly effects: readonly Effect[];
}

/** The `Press` of a mouse or pointer event. `canvas`: its `getBoundingClientRect()`. */
export function pressOf(
  event: Pick<MouseEvent, 'clientX' | 'clientY' | 'button' | 'shiftKey' | 'altKey' | 'ctrlKey' | 'metaKey'>,
  canvas: { readonly left: number; readonly top: number },
): Press {
  return {
    x: event.clientX - canvas.left, y: event.clientY - canvas.top, button: event.button,
    shift: event.shiftKey, alt: event.altKey, mod: event.ctrlKey || event.metaKey,
  };
}

const DRAG_PX = 3; // less is a click

// ──── Down ────

/** `trace`: the vocal trace if it is shown, so a click on it can be heard. */
export function pointerDown(stage: Stage, playback: Playback, press: Press, trace: PitchTrack | null = null): Reaction {
  const { x, y } = press;
  const at = { ...stage, pointer: { x, y } };
  if (press.button !== 0 || stage.gesture) return { stage: at, effects: [] };
  const { editor, view } = stage;
  const beat = xToBeat(view, x);

  const withEditor = (next: EditorState, effects: Effect[] = []): Reaction => ({ stage: { ...at, editor: next }, effects });
  const seek = (next: EditorState): Reaction => withEditor(next, [{ do: 'seek', ms: insideSong(editor, msAt(editor, beat)) }]);
  const drag = (before: EditorState, what: GestureStart, effects: Effect[] = []): Reaction => ({
    stage: { ...at, editor: before, gesture: {
      ...what, before, start: { x, y }, beat, moved: false, marks: marksFor(stage, playback, before, { ...what, beat }), snapped: null, selection: null,
    } }, effects,
  });

  if (editor.pickMode) {
    const next = picked(editor, view, x);
    return next ? { stage: { ...at, editor: next, view: settle(view, editor, next) }, effects: [] } : { stage: at, effects: [] };
  }

  const blade = stage.blade && !press.alt && !press.mod && !playback.playing;
  const cut = blade ? cutAt(stage, playback, press) : null;
  if (cut) {
    const next = splitNote(selectNote(editor, cut.id), cut.beat);
    return { stage: { ...at, editor: next, view: settle(view, editor, next) }, effects: [] };
  }

  const hit = hitAt(stage, playback, press, press.mod);
  switch (hit.on) {
    case 'cleanup': {
      const { range: { id, recorded }, part } = hit;
      const selected = selectCleanup(editor, id);
      return recorded ? withEditor(selected) : drag(selected, { kind: 'cleanup', id, part });
    }
    case 'downbeat': return drag(editor, { kind: 'downbeat', by: 0 });
    case 'loop': return drag(editor, { kind: 'loopEdge', edge: hit.edge });
    case 'playhead': return drag(editor, { kind: 'playhead' }, [{ do: 'scrub', ms: playback.playheadMs }]);
    case 'ruler': {
      // The playhead comes to the mouse and goes along with it
      if (!press.shift && !press.mod) return playback.playing ? seek(editor) : drag(editor, { kind: 'playhead' }, [{ do: 'scrub', ms: insideSong(editor, msAt(editor, beat)) }]);
      const started = drag(editor, { kind: 'loop' });
      return { ...started, stage: { ...started.stage, editor: setLoop(editor, beat, beat) } };
    }
  }
  if (playback.playing) return seek(editor);
  if (press.alt) {
    // A click only moves the playhead; what is dragged doesn't snap
    const held = press.mod || stage.blade ? null : pointerDown(stage, playback, { ...press, alt: false }).stage;
    if (!held?.gesture || held.gesture.kind === 'tone') return seek(editor);
    const silent = held.gesture.kind === 'notes' ? { ...held.gesture, tone: NaN } : held.gesture;
    return { stage: { ...held, gesture: { ...silent, selection: editor.selection } }, effects: [] };
  }
  // A note too short to cut, or cut there already, stays as it is
  if (blade) return hit.on === 'note' ? { stage: at, effects: [] } : seek(editor);

  const { selection } = editor;
  const pressed = selection.kind === 'cleanup' ? clearSelection(editor) : editor;
  switch (hit.on) {
    case 'boundary': return drag(pressed, { kind: 'boundary' });
    case 'flag': return drag(selectFlag(pressed, hit.flag.id), { kind: 'flag', id: hit.flag.id });
    case 'break': return drag(selectNote(pressed, hit.line.id), { kind: 'break' });
    case 'note': {
      const { note, part } = hit;
      if (press.mod) return withEditor(toggleNote(pressed, note.id));
      const selected = pressNote(pressed, note.id);
      return part === 'body'
        ? drag(selected, { kind: 'notes', id: note.id, pitch: yToPitch(view, y), tone: note.pitch }, [{ do: 'tone', pitch: note.pitch }])
        : drag(selected, { kind: 'resize', edge: part });
    }
  }
  if (press.mod) return drag(pressed, { kind: 'box', pitch: yToPitch(view, y) });
  const pitch = trace && tracedPitchAt(stage, trace, press);
  return pitch !== null ? drag(pressed, { kind: 'tone' }, [{ do: 'tone', pitch }]) : seek(pressed);
}

type Without<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never;
type GestureStart = Without<Gesture, 'before' | 'start' | 'beat' | 'moved' | 'marks' | 'snapped' | 'selection'>;

// ──── Move ────

/**
 * The pointer moved, with or without a button held. While it is held beyond the canvas the view scrolls a step for each
 * call: call it again with the same press to go on scrolling.
 */
export function pointerMove(stage: Stage, press: Press): Reaction {
  const { x, y } = press;
  const { gesture } = stage;
  const at = { ...stage, pointer: { x, y } };
  if (!gesture) return { stage: at, effects: [] };
  const moved = gesture.moved || Math.abs(x - gesture.start.x) > DRAG_PX || Math.abs(y - gesture.start.y) > DRAG_PX;
  return moved ? dragTo({ ...at, gesture: { ...gesture, moved } }, { ...gesture, moved }, press) : { stage: at, effects: [] };
}

function dragTo(stage: Stage, gesture: Gesture, { x, y, shift, alt }: Press): Reaction {
  const { before } = gesture;
  const range = scrollRange(before);
  const snaps = stage.snapping && !alt;
  const result = (editor: EditorState, view: Viewport, effects: Effect[] = []): Reaction =>
    ({ stage: { ...stage, editor, view, gesture: { ...gesture, snapped: snaps ? markUnder(editor, gesture) : null } }, effects });
  // The view goes along first: what is dragged stays under the pointer
  const scrolled = scrollAtEdge(stage.view, x, range);
  const moves = (view: Viewport, toX: number) => {
    const by = xToBeat(view, toX) - gesture.beat;
    return snaps ? snapBy(gesture, by, view) : by;
  };
  const beats = moves(scrolled, x);
  const shown = clamp(x, 1, stage.view.width - 1); // the loop's ends stay on the canvas

  switch (gesture.kind) {
    case 'notes': {
      const note = before.chart.notes.filter(isNote).find(n => n.id === gesture.id)!;
      const { min, max } = stage.view.pitches;
      const pitch = shift ? 0 : clamp(Math.round(yToPitch(scrolled, y) - gesture.pitch), Math.min(0, min - note.pitch), Math.max(0, max - note.pitch));
      const tone = note.pitch + pitch;
      const next = result(moveNotes(before, { beats: Math.round(beats), pitch }), scrolled);
      if (tone === gesture.tone || selectedNotes(before).length > 1) return next;
      return { stage: { ...next.stage, gesture: { ...gesture, tone, snapped: next.stage.gesture!.snapped } }, effects: [{ do: 'tone', pitch: tone }] };
    }
    case 'resize': return result(resizeNote(before, gesture.edge, beats), scrolled);
    case 'boundary': return result(moveBoundary(before, beats), scrolled);
    case 'break': return result(moveBreak(before, beats), scrolled);
    case 'flag': {
      const flag = before.flags.find(f => f.id === gesture.id);
      return flag ? result(moveFlag(before, flag.id, flag.beat + beats), scrolled) : { stage, effects: [] };
    }
    case 'loop': return result(setLoop(before, gesture.beat, gesture.beat + moves(scrolled, shown)), scrolled);
    case 'loopEdge': {
      const edge = (before.loop ?? rangeBeats(before))?.[gesture.edge === 'start' ? 'startBeat' : 'endBeat'] ?? 0;
      return result(moveLoopEdge(before, gesture.edge, edge + moves(scrolled, shown)), scrolled);
    }
    case 'cleanup': {
      const ms = msAt(before, gesture.beat + moves(stage.view, x)) - msAt(before, gesture.beat);
      const next = moveCleanup(before, gesture.id, gesture.part, ms);
      return result(next, scrollWithRange(stage.view, next, gesture.id, gesture.part, ms));
    }
    case 'downbeat': return { stage: { ...stage, gesture: { ...gesture, by: xToBeat(stage.view, x) - gesture.beat } }, effects: [] };
    case 'playhead': {
      const beat = gesture.beat + moves(scrolled, clamp(x, 0, stage.view.width));
      return result(before, scrolled, [{ do: 'scrub', ms: insideSong(before, msAt(before, beat)) }]);
    }
    case 'box': case 'tone': return { stage, effects: [] };
  }
}

/** The dragged end of a cleanup range stays on the screen, of a whole range the one ahead. */
function scrollWithRange(view: Viewport, editor: EditorState, id: number, part: 'range' | 'start' | 'end', byMs: number): Viewport {
  const range = editor.chart.cleanup.find(r => r.id === id);
  if (!range) return view;
  const left = beatToX(view, beatAt(editor, range.startMs)) - 12;
  const right = beatToX(view, beatAt(editor, range.endMs)) - (view.width - 12);
  const atStart = part === 'start' || (part === 'range' && byMs < 0);
  return scrollBy(view, atStart ? Math.min(0, left) : Math.max(0, right), scrollRange(editor));
}

// ──── Up, or not at all ────

export function pointerUp(stage: Stage, press: Press): Reaction {
  if (!stage.gesture) return { stage, effects: [] };
  const last = pointerMove(stage, press);
  const gesture = last.stage.gesture!;
  const { before } = gesture;
  if (gesture.selection && !gesture.moved) {
    const ms = insideSong(before, msAt(before, gesture.beat));
    return { stage: { ...last.stage, editor: { ...before, selection: gesture.selection }, gesture: null }, effects: [{ do: 'seek', ms }] };
  }
  let { editor } = last.stage;
  if (gesture.kind === 'notes' && !gesture.moved && selectedNotes(editor).length > 1) {
    editor = selectNote(editor, gesture.id); // a click into a group: only this one
  } else if (gesture.kind === 'downbeat') {
    editor = alignGrid(before, gesture.by);
  } else if (gesture.kind === 'box' && gesture.moved) {
    const { view } = last.stage;
    editor = selectBox(before, {
      fromBeat: gesture.beat, toBeat: xToBeat(view, press.x), ...boxPitches(view, gesture.pitch, yToPitch(view, press.y)),
    });
  }
  return {
    stage: { ...last.stage, editor, gesture: null, view: settle(last.stage.view, before, editor) },
    effects: [...last.effects, ...ending(gesture)],
  };
}

const ending = ({ kind }: Gesture): Effect[] =>
  (kind === 'playhead' ? [{ do: 'scrubEnd' }] : kind === 'notes' || kind === 'tone' ? [{ do: 'toneEnd' }] : []);

/** The band in the model's terms, where a note is exactly one row high; drawn it may be higher or lower. */
function boxPitches(view: Viewport, from: number, to: number): { fromPitch: number; toPitch: number } {
  const more = (noteHeight(view) / rowHeight(view) - 1) / 2;
  return { fromPitch: Math.min(from, to) - more, toPitch: Math.max(from, to) + more };
}

/** The drag is taken back: Escape, or the system took the pointer (`pointercancel`). */
export function cancelGesture(stage: Stage): Reaction {
  const { gesture } = stage;
  return gesture ? { stage: { ...stage, editor: gesture.before, gesture: null }, effects: ending(gesture) } : { stage, effects: [] };
}

/** The pointer left the canvas. */
export const pointerLeave = (stage: Stage): Stage => (stage.pointer && !stage.gesture ? { ...stage, pointer: null } : stage);

// ──── Double click, menu, wheel ────

/** A double click on an empty place selects the note there, or the nearest; its first click has put the playhead there.
 * On a note nothing more happens: the first click has selected it, and the app lets its text be written (`lyricAt`). */
export function doubleClick(stage: Stage, playback: Playback, press: Press): Stage {
  if (stage.gesture || stage.editor.pickMode || stage.blade || press.mod || lyricAt(stage, playback, press) !== null || hitAt(stage, playback, press).on !== 'empty') return stage;
  const beat = playback.playing ? playheadBeat(stage, playback) : xToBeat(stage.view, press.x);
  return { ...stage, editor: selectAtPlayhead(stage.editor, beat) };
}

/** The menu opens (`contextmenu`); what it is for gets selected. Not while the song plays. `trace`: the vocal trace if it is
 * shown. */
export function openMenu(stage: Stage, playback: Playback, press: Press, trace: PitchTrack | null = null): Reaction {
  if (playback.playing || stage.gesture) return { stage, effects: [] };
  const { editor } = stage;
  const target = menuTargetAt(stage, press, trace);
  const selected = target.on === 'note' ? pressNote(editor, target.id) : target.on === 'break' ? selectNote(editor, target.id)
    : target.on === 'flag' ? selectFlag(editor, target.id) : target.on === 'cleanup' ? selectCleanup(editor, target.id)
      : target.on === 'empty' ? pressEmpty(editor) : editor;
  return { stage: { ...stage, editor: selected }, effects: [{ do: 'openMenu', target, at: { x: press.x, y: press.y } }] };
}

export interface WheelTurn extends Point {
  readonly deltaX: number;
  readonly deltaY: number;
  readonly shift: boolean;
  readonly mod: boolean;
}

/** A notch of a wheel, about 100, is a quarter closer or further; two fingers on a pad send a few at a time. */
const WHEEL_ZOOM = 0.0025;

/** With Ctrl the wheel zooms around the pointer, else it scrolls sideways (with Shift also a wheel that only goes up and
 * down). */
export function wheel(stage: Stage, { x, deltaX, deltaY, shift, mod }: WheelTurn): Stage {
  const range = scrollRange(stage.editor);
  const sideways = deltaX || (shift ? deltaY : 0);
  const view = mod ? zoomTo(stage.view, stage.view.zoom * Math.exp(-deltaY * WHEEL_ZOOM), range, x)
    : Math.abs(sideways) > 1 ? scrollBy(stage.view, sideways, range) : stage.view;
  return view === stage.view ? stage : { ...stage, view };
}
