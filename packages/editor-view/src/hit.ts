/** What is under a point: for pressing, for the cursor, the tooltip and the menu. */
import { isBreak, isNote } from '@uk/chart';
import type { ChartBreak, ChartNote, ChartProblem, PitchFrame, ProblemKind } from '@uk/chart';
import {
  beatAt, endOf, isEditable, metronomeIntervals, msAt, noteFromTrace, pick, touchingPair,
} from '@uk/editor-model';
import type { CleanupRange, DoubtPlace, EditorState, Flag } from '@uk/editor-model';
import { markersShown, playheadBeat, shownDownbeat } from './stage.ts';
import type { Playback, Stage } from './stage.ts';
import type { PitchTrack } from './tracks.ts';
import { beatToX, noteHeight, notesBottom, waveTop, waveHeight, pitchToY, rulerTop, stepOf, xToBeat, yToPitch } from './viewport.ts';
import type { Point, Viewport } from './viewport.ts';

/** How near is near enough, in pixels. */
export const REACH = {
  loop: 8, playhead: 10, downbeat: 8, flag: 8, break: 6, boundary: 6, cleanupEdge: 2,
  /** Of a note, from inside; a third of it at most, so a short one can still be moved. */
  noteEdge: 5,
} as const;

export type Hit =
  | { readonly on: 'cleanup'; readonly range: CleanupRange; readonly part: 'range' | 'start' | 'end' }
  | { readonly on: 'downbeat' | 'playhead' | 'ruler' | 'boundary' | 'empty' }
  | { readonly on: 'loop'; readonly edge: 'start' | 'end' }
  | { readonly on: 'flag'; readonly flag: Flag }
  | { readonly on: 'note'; readonly note: ChartNote; readonly part: 'body' | 'left' | 'right' }
  | { readonly on: 'break'; readonly line: ChartBreak };

/** What a press at this point takes hold of. While the song plays only what doesn't change the notes. `adding`: with Ctrl,
 * when a note is only put into the selection or taken out. */
export function hitAt(stage: Stage, playback: Playback, point: Point, adding = false): Hit {
  const { editor, view } = stage;
  const { x, y } = point;
  const near = (beat: number, reach: number) => Math.abs(x - beatToX(view, beat)) <= reach;
  const { loop, flags } = editor;

  if (overMarkers(stage, playback, y)) {
    if (near(nearestDownbeat(stage, x), REACH.downbeat)) return { on: 'downbeat' };
  } else {
    const cleanup = cleanupAt(editor, view, point);
    if (cleanup) return cleanup;
  }
  if (loop && near(loop.startBeat, REACH.loop)) return { on: 'loop', edge: 'start' };
  if (loop && near(loop.endBeat, REACH.loop)) return { on: 'loop', edge: 'end' };
  // The range without a loop only on the ruler, and only where something is marked
  const overRuler = y >= rulerTop(view) && y < rulerTop(view) + view.sizes.ruler;
  if (!loop && editor.range && overRuler) {
    const { inBeat, outBeat } = editor.range;
    if (inBeat !== null && near(inBeat, REACH.loop)) return { on: 'loop', edge: 'start' };
    if (outBeat !== null && near(outBeat, REACH.loop)) return { on: 'loop', edge: 'end' };
  }
  if (!playback.playing && playback.playheadMs > 0 && near(playheadBeat(stage, playback), REACH.playhead)) return { on: 'playhead' };
  if (overRuler) return { on: 'ruler' };
  if (playback.playing) return { on: 'empty' };

  if (!adding) {
    if (onBoundary(editor, view, point)) return { on: 'boundary' };
    const flag = flags.find(f => near(f.beat, REACH.flag));
    if (flag) return { on: 'flag', flag };
  }
  const note = noteAt(editor, view, point);
  if (note) return { on: 'note', note, part: adding || inGroup(editor, note) ? 'body' : partOf(view, note, x) };
  const line = breakAt(editor, view, x);
  return line ? { on: 'break', line } : { on: 'empty' };
}

const overMarkers = (stage: Stage, playback: Playback, y: number): boolean =>
  y < stage.view.sizes.markers && markersShown(stage, playback);

/** The start of a measure nearest to x. */
function nearestDownbeat(stage: Stage, x: number): number {
  const first = shownDownbeat(stage);
  const { measure } = metronomeIntervals(stage.editor.chart);
  return first + Math.round((xToBeat(stage.view, x) - first) / measure) * measure;
}

function cleanupAt(editor: EditorState, view: Viewport, { x, y }: Point): Extract<Hit, { on: 'cleanup' }> | null {
  if (!view.waveform || y < waveTop(view) || y > waveTop(view) + waveHeight(view)) return null;
  for (const range of editor.chart.cleanup.toReversed()) {
    const left = beatToX(view, beatAt(editor, range.startMs));
    const right = beatToX(view, beatAt(editor, range.endMs));
    if (Math.abs(x - left) <= REACH.cleanupEdge) return { on: 'cleanup', range, part: 'start' };
    if (Math.abs(x - right) <= REACH.cleanupEdge) return { on: 'cleanup', range, part: 'end' };
    if (x >= left && x <= right) return { on: 'cleanup', range, part: 'range' };
  }
  return null;
}

/** Where two selected notes touch, at the height of either. */
function onBoundary(editor: EditorState, view: Viewport, { x, y }: Point): boolean {
  const pair = touchingPair(editor);
  return pair !== null && Math.abs(x - beatToX(view, pair.beat)) <= REACH.boundary
    && (inRow(view, pair.left.pitch, y) || inRow(view, pair.right.pitch, y));
}

const inRow = (view: Viewport, pitch: number, y: number, more = 0): boolean =>
  Math.abs(y - pitchToY(view, pitch)) <= noteHeight(view) / 2 + more;

const covers = (view: Viewport, note: ChartNote, { x, y }: Point, more = 0): boolean =>
  x >= beatToX(view, note.startBeat) && x <= beatToX(view, endOf(note)) && inRow(view, note.pitch, y, more);

/** The note drawn on top, of those the user can edit. */
const noteAt = (editor: EditorState, view: Viewport, point: Point): ChartNote | null =>
  editor.chart.notes.findLast((n): n is ChartNote => isNote(n) && isEditable(editor, n) && covers(view, n, point)) ?? null;

const breakAt = (editor: EditorState, view: Viewport, x: number): ChartBreak | null =>
  editor.chart.notes.find((n): n is ChartBreak =>
    isBreak(n) && isEditable(editor, n) && Math.abs(x - beatToX(view, n.startBeat)) <= REACH.break) ?? null;

const inGroup = ({ selection }: EditorState, note: ChartNote): boolean =>
  selection.kind === 'notes' && selection.ids.size > 1 && selection.ids.has(note.id);

function partOf(view: Viewport, note: ChartNote, x: number): 'body' | 'left' | 'right' {
  const width = note.duration * view.zoom;
  const inside = x - beatToX(view, note.startBeat);
  const edge = Math.min(REACH.noteEdge, width / 3);
  return inside < edge ? 'left' : width - inside < edge ? 'right' : 'body';
}

// ──── The cursor ────

export type Cursor = 'default' | 'move' | 'col-resize' | 'ew-resize' | 'crosshair' | 'not-allowed';

/** For the canvas's style. */
export function cursorOf(stage: Stage, playback: Playback): Cursor {
  const { editor, view, gesture, pointer } = stage;
  if (gesture) return gestureCursor(gesture.kind);
  if (!pointer) return 'default';
  if (editor.pickMode) return picked(editor, view, pointer.x) ? 'crosshair' : 'not-allowed';
  if (editor.clipboard) return 'crosshair';
  if (stage.blade && !playback.playing && noteAt(editor, view, pointer)) return 'crosshair';
  const hit = hitAt(stage, playback, pointer);
  switch (hit.on) {
    case 'cleanup': return hit.range.recorded ? 'default' : hit.part === 'range' ? 'move' : 'col-resize';
    case 'note': return hit.part === 'body' ? 'move' : 'col-resize';
    case 'downbeat': case 'boundary': return 'ew-resize';
    case 'ruler': case 'empty': return 'default';
    default: return 'col-resize';
  }
}

function gestureCursor(kind: NonNullable<Stage['gesture']>['kind']): Cursor {
  switch (kind) {
    case 'notes': case 'cleanup': return 'move';
    case 'downbeat': case 'boundary': return 'ew-resize';
    case 'box': case 'tone': return 'default';
    default: return 'col-resize';
  }
}

/** Where the blade would cut the note under a point: at a whole beat inside it. null: there is nothing to cut. */
export function cutAt({ editor, view }: Stage, playback: Playback, point: Point): { readonly id: number; readonly beat: number } | null {
  const note = playback.playing ? null : noteAt(editor, view, point);
  const beat = Math.round(xToBeat(view, point.x));
  return note && beat > note.startBeat && beat < endOf(note) ? { id: note.id, beat } : null;
}

/** The note whose text a double click at this point writes: the one there, or the syllable in the strip below the notes. */
export function lyricAt({ editor, view, blade }: Stage, playback: Playback, point: Point): number | null {
  if (playback.playing || blade || editor.pickMode) return null;
  const inStrip = !!view.sizes.workshopLyrics && point.y >= notesBottom(view) && point.y < notesBottom(view) + view.sizes.workshopLyrics;
  if (!inStrip) return noteAt(editor, view, point)?.id ?? null;
  const beat = xToBeat(view, point.x);
  return editor.chart.notes.findLast(n => isNote(n) && isEditable(editor, n) && beat >= n.startBeat && beat < endOf(n))?.id ?? null;
}

/** The chart after a click at x while something is picked; null if it would be refused. */
export function picked(editor: EditorState, view: Viewport, x: number): EditorState | null {
  const next = pick(editor, xToBeat(view, x), stepOf(editor, view));
  return next.pickMode ? null : next;
}

// ──── The tooltip ────

export interface NoteTip {
  readonly note: ChartNote;
  /** What is probably wrong with it (`PROBLEM_TEXT` in packages/chart). */
  readonly problems: readonly ProblemKind[];
  /** What the engine wasn't sure about in its line. */
  readonly doubts: readonly DoubtPlace['doubt'][];
  /** The pointer is on the red dot: no space after the syllable, so the word goes on in the next note. */
  readonly joined: boolean;
}

/** What to explain about the note under the pointer, the one on top. `problems`: the list of `problemsOf`. */
export function tipAt(stage: Stage, problems: readonly (ChartProblem | DoubtPlace)[]): NoteTip | null {
  const { editor, view, gesture, pointer } = stage;
  if (gesture || !pointer) return null;
  const under = editor.chart.notes.filter(isNote).filter(n => covers(view, n, pointer, 2));
  const note = under.findLast(n => isEditable(editor, n)) ?? under.at(-1);
  if (!note) return null;
  const own = problems.filter(p => p.ids.includes(note.id));
  const kinds = [...new Set(own.flatMap(p => ('doubt' in p ? [] : p.kind)))];
  const doubts = own.flatMap(p => ('doubt' in p ? p.doubt : []));
  const dot = { x: beatToX(view, endOf(note)) - 4, y: pitchToY(view, note.pitch) - noteHeight(view) / 2 + 4 };
  const joined = !note.syllable.endsWith(' ') && Math.hypot(pointer.x - dot.x, pointer.y - dot.y) <= 6;
  return own.length || joined ? { note, problems: kinds, doubts, joined } : null;
}

// ──── The menu ────

/** What a menu is for, and what its entries need: the beat for a split, a paste, a new note or flag. */
export type MenuTarget =
  /** Notes are waiting to be placed. */
  | { readonly on: 'paste'; readonly beat: number }
  | { readonly on: 'cleanup'; readonly id: number; readonly ms: number }
  | { readonly on: 'waveform'; readonly ms: number }
  | { readonly on: 'note' | 'break' | 'flag'; readonly id: number; readonly beat: number }
  /** `traced`: the note "from the vocal trace" would make here. */
  | {
    readonly on: 'empty'; readonly beat: number; readonly pitch: number;
    readonly traced: { readonly beat: number; readonly pitch: number; readonly duration: number } | null;
  };

export function menuTargetAt(stage: Stage, point: Point, trace: PitchTrack | null = null): MenuTarget {
  const { editor, view } = stage;
  const beat = xToBeat(view, point.x);
  if (editor.clipboard) return { on: 'paste', beat: Math.round(beat) };
  if (view.waveform && point.y >= waveTop(view) && point.y < waveTop(view) + waveHeight(view)) {
    const ms = msAt(editor, beat);
    const cleanup = cleanupAt(editor, view, point);
    return cleanup ? { on: 'cleanup', id: cleanup.range.id, ms } : { on: 'waveform', ms };
  }
  const note = noteAt(editor, view, point);
  if (note) return { on: 'note', id: note.id, beat };
  const line = breakAt(editor, view, point.x);
  if (line) return { on: 'break', id: line.id, beat };
  const flag = editor.flags.find(f => Math.abs(point.x - beatToX(view, f.beat)) <= REACH.flag);
  if (flag) return { on: 'flag', id: flag.id, beat: flag.beat };
  const place = { beat: Math.round(beat), pitch: Math.round(yToPitch(view, point.y)) };
  return { on: 'empty', ...place, traced: trace && noteFromTrace(framesOf(editor, trace), place, stepOf(editor, view), pauseOf(editor, trace)) };
}

/** The trace as the model wants it: whole semitones, at beats. */
function framesOf(editor: EditorState, { timesMs, pitches }: PitchTrack): PitchFrame[] {
  return Array.from(timesMs, (ms, i) => ({ beat: beatAt(editor, ms), pitch: Math.round(pitches[i]!) }))
    .filter(frame => !Number.isNaN(frame.pitch));
}

/** Beats without a voice after which it is another note. A single moment may be missing. */
const pauseOf = ({ chart }: EditorState, { stepMs }: PitchTrack): number => 2.5 * stepMs * chart.bpm / 15000;

/** The pitch of the vocal trace at a point over a note, null without one. */
export function tracedPitchAt(stage: Stage, { timesMs, pitches }: PitchTrack, point: Point): number | null {
  const { editor, view } = stage;
  const beat = xToBeat(view, point.x);
  const pitch = yToPitch(view, point.y);
  const { notes } = editor.chart;
  let found: number | null = null;
  let least = Infinity;
  for (let i = 0; i < timesMs.length; i++) {
    const at = beatAt(editor, timesMs[i]!);
    const beats = Math.abs(at - beat);
    const semitones = Math.abs(pitches[i]! - pitch);
    if (!(beats <= 1 && semitones <= 1) || beats + semitones * 0.5 >= least) continue;
    if (!notes.some(n => isNote(n) && at >= n.startBeat && at <= endOf(n))) continue;
    [found, least] = [Math.round(pitches[i]!), beats + semitones * 0.5];
  }
  return found;
}
