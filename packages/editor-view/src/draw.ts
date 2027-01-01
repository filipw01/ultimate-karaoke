/**
 * One frame of the editor's canvas. Nothing is kept between two frames: the app calls this when something changed, and for
 * every animation frame while the song plays.
 */
import { beatAt, clamp, metronomeIntervals, msAt, rangeBeats, snapTo } from '@uk/editor-model';
import type { PickMode } from '@uk/editor-model';
import { drawMusic } from './draw-music.ts';
import { drawNotes, drawPaste } from './draw-notes.ts';
import { drawCleanup, drawDots, drawPitchLine, drawSung, drawWaveform } from './draw-sound.ts';
import { drawBlade, drawSnap } from './draw-tools.ts';
import { hitAt, picked } from './hit.ts';
import type { Scene } from './scene.ts';
import { NO_DASH, drawDiamond, drawLevel, drawText, drawUpright } from './shapes.ts';
import { markersShown, playheadBeat, shownDownbeat } from './stage.ts';
import {
  beatToX, formatRuler, formatTime, guideBottom, notesBottom, notesTop, pitchName, pitchToY, rulerStep, rulerTop, stepOf, xToBeat,
} from './viewport.ts';

type Context = CanvasRenderingContext2D;

const PLACE_DASH = [6, 4];
const GUIDE_DASH = [5, 3];
const PICK_DASH = [3, 3];
const FLAG_DASH = [5, 3];
const FLAG_DASH_SELECTED = [6, 4];
/** Fine lines are only drawn from this zoom on; from there on they are what dragging snaps to. */
const FINE_ZOOM = 4;

/** `ctx` is scaled so that its units are CSS pixels (`setTransform(devicePixelRatio, …)`). */
export function drawFrame(ctx: Context, scene: Scene): void {
  const { view, theme } = scene;
  ctx.globalAlpha = 1;
  ctx.textBaseline = 'alphabetic';
  ctx.fillStyle = theme.background;
  ctx.fillRect(0, 0, view.width, view.height);

  drawWaveform(ctx, scene);
  drawCleanup(ctx, scene);
  drawMusic(ctx, scene);
  drawRows(ctx, scene);
  drawGrid(ctx, scene);
  drawLyrics(ctx, scene);
  drawPlaces(ctx, scene);
  drawPick(ctx, scene);
  drawDownbeat(ctx, scene);
  drawRuler(ctx, scene);
  drawDoubts(ctx, scene);
  drawNotes(ctx, scene);

  if (scene.pitchLine) drawPitchLine(ctx, scene, scene.pitchLine, theme.pitchLine);
  if (scene.recordedPitchLine) drawPitchLine(ctx, scene, scene.recordedPitchLine, theme.recordedPitchLine);
  if (scene.voice) drawSung(ctx, scene, scene.voice, theme.voice, 1, true);
  if (scene.mic) drawSung(ctx, scene, scene.mic, theme.mic, scene.tolerance ?? 1, false);
  if (scene.micDots) drawDots(ctx, scene, scene.micDots, theme.micDots);

  drawRange(ctx, scene);
  drawPaste(ctx, scene);
  drawBox(ctx, scene);
  drawFlags(ctx, scene);
  drawSnap(ctx, scene);
  drawBlade(ctx, scene);
  drawHover(ctx, scene);
  drawPlayhead(ctx, scene);
}

// ──── Behind the notes ────

/** A line between two pitches, a stronger one below each C, and the C's name. */
function drawRows(ctx: Context, { view, theme: { rows, fonts } }: Scene): void {
  const { min, max } = view.pitches;
  for (let pitch = min; pitch <= max + 1; pitch++) {
    const isC = pitch % 12 === 0;
    drawLevel(ctx, pitchToY(view, pitch - 0.5), view.width, isC ? rows.octave : rows.line, isC ? 1 : 0.5);
    if (isC && pitch <= max) drawText(ctx, pitchName(pitch), 2, pitchToY(view, pitch) + 3, fonts.label, rows.label);
  }
}

/** Lines nearer to each other than this are left out, and of the measures only every second, fourth … is drawn. */
const LEAST_PX = { line: 5, measure: 16 } as const;

/** The measures, beats and their halves, counted from the downbeat; close up every UltraStar beat. */
function drawGrid(ctx: Context, scene: Scene): void {
  const { editor, view, metronome, theme: { grid } } = scene;
  const { measure, click } = metronomeIntervals(editor.chart);
  if (view.zoom >= FINE_ZOOM) drawBeats(ctx, scene, 1, click / 2, grid.single, 0.3);
  if (click / 2 * view.zoom >= LEAST_PX.line) drawBeats(ctx, scene, click / 2, click, grid.half, 0.5);
  if (click * view.zoom >= LEAST_PX.line) drawBeats(ctx, scene, click, measure, metronome ? grid.beatClicked : grid.beat, 1);
  const some = 2 ** Math.max(0, Math.ceil(Math.log2(LEAST_PX.measure / (measure * view.zoom))));
  drawBeats(ctx, scene, measure * some, Infinity, metronome ? grid.measureClicked : grid.measure, 2);
}

/** Lines `step` beats apart, without those where the stronger ones are. */
function drawBeats(ctx: Context, scene: Scene, step: number, stronger: number, color: string, width: number): void {
  const { view } = scene;
  const first = shownDownbeat(scene);
  const top = notesTop(view);
  const bottom = notesBottom(view);
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.beginPath();
  const last = Math.floor((xToBeat(view, view.width) - first) / step);
  for (let i = Math.ceil((xToBeat(view, 0) - first) / step); i <= last; i++) {
    const ratio = i * step / stronger;
    if (stronger !== Infinity && Math.abs(ratio - Math.round(ratio)) < 1e-4) continue;
    const x = beatToX(view, first + i * step);
    ctx.moveTo(x, top);
    ctx.lineTo(x, bottom);
  }
  ctx.stroke();
}

const onScreen = ({ view }: Scene, x: number): boolean => x >= -1 && x <= view.width + 1;

/** GAP, END and START. */
function drawPlaces(ctx: Context, scene: Scene): void {
  const { editor, theme, arranged } = scene;
  const { startSec, endMs } = editor.chart;
  drawPlace(ctx, scene, 0, '', theme.gap);
  if (endMs !== null) drawPlace(ctx, scene, beatAt(editor, endMs), 'END', theme.end);
  if (startSec !== null) {
    drawPlace(ctx, scene, beatAt(editor, startSec * 1000), 'START', arranged.startWrong ? theme.startWrong : theme.start);
  }
}

function drawPlace(ctx: Context, scene: Scene, beat: number, label: string, color: string): void {
  const x = beatToX(scene.view, beat);
  if (!onScreen(scene, x)) return;
  drawUpright(ctx, x, 0, guideBottom(scene.view), color, 2, PLACE_DASH);
  if (label) drawText(ctx, label, x, 12, scene.theme.fonts.marker, color, 'center');
}

const PICK_LABELS: Readonly<Record<PickMode, string>> = { gap: 'GAP', start: 'START', end: 'END', downbeat: 'DOWNBEAT' };

/** What a click would set, under the pointer. */
function drawPick(ctx: Context, scene: Scene): void {
  const { editor, view, theme, pointer } = scene;
  const { pickMode } = editor;
  if (!pickMode || !pointer) return;
  const snaps = pickMode === 'gap' || pickMode === 'downbeat';
  const beat = snaps ? snapTo(xToBeat(view, pointer.x), stepOf(editor, view)) : xToBeat(view, pointer.x);
  const ms = Math.round(msAt(editor, beat));
  if (ms < 0 && pickMode !== 'downbeat') return;
  const x = beatToX(view, beat);
  const color = pickMode === 'gap' ? theme.gap : pickMode === 'end' ? theme.end : pickMode === 'downbeat' ? theme.downbeat.line
    : picked(editor, view, pointer.x) ? theme.start : theme.startWrong;
  const value = pickMode === 'downbeat' ? '' : pickMode === 'start' ? ` ${(ms / 1000).toFixed(2)}s` : ` ${ms}ms`;
  ctx.globalAlpha = 0.85;
  if (pickMode === 'downbeat') drawUpright(ctx, x, 0, guideBottom(view), color, 2, PICK_DASH);
  else drawUpright(ctx, x, 0, guideBottom(view), color, 2.5);
  ctx.globalAlpha = 1;
  drawText(ctx, PICK_LABELS[pickMode] + value, x, 12, theme.fonts.marker, color, 'center');
}

/** The picked downbeat, and the markers to drag at every measure. */
function drawDownbeat(ctx: Context, scene: Scene): void {
  const { editor, view, pointer, gesture, theme: { downbeat } } = scene;
  const first = shownDownbeat(scene);
  const x = beatToX(view, first);
  if (editor.chart.metronome.anchorBeat !== null && onScreen(scene, x)) {
    drawUpright(ctx, x, 0, guideBottom(view), downbeat.line, 2, GUIDE_DASH);
  }
  if (!markersShown(scene, scene)) return;
  const active = gesture ? gesture.kind === 'downbeat' : pointer !== null && hitAt(scene, scene, pointer).on === 'downbeat';
  const { measure } = metronomeIntervals(editor.chart);
  const size = 5;
  const last = Math.floor((xToBeat(view, view.width + size) - first) / measure);
  for (let i = Math.ceil((xToBeat(view, -size) - first) / measure); i <= last; i++) {
    drawDiamond(ctx, beatToX(view, first + i * measure), view.sizes.markers / 2, size,
      active ? downbeat.active : downbeat.marker, active ? downbeat.activeBorder : downbeat.border);
  }
}

const DOUBT_PX = 4;

/** A strip over the line the engine wasn't sure about, or over the singing without notes, and a light veil below it. */
function drawDoubts(ctx: Context, { view, arranged, theme }: Scene): void {
  const top = notesTop(view);
  ctx.fillStyle = theme.doubt;
  for (const { beat, endBeat } of arranged.doubts) {
    if (endBeat === null) continue;
    const from = Math.max(0, beatToX(view, beat));
    const width = Math.min(view.width, Math.max(beatToX(view, beat) + DOUBT_PX, beatToX(view, endBeat))) - from;
    if (width <= 0) continue;
    ctx.globalAlpha = 0.06;
    ctx.fillRect(from, top, width, notesBottom(view) - top);
    ctx.globalAlpha = 1;
    ctx.fillRect(from, top, width, DOUBT_PX);
  }
}

/** One syllable per note of the active voice, aligned to its start beat. */
function drawLyrics(ctx: Context, scene: Scene): void {
  const { view, arranged: { sung }, theme } = scene;
  const height = view.sizes.workshopLyrics;
  if (!height) return;
  const top = notesBottom(view);
  ctx.fillStyle = theme.ruler.background;
  ctx.fillRect(0, top, view.width, height);
  ctx.font = theme.fonts.label;
  ctx.textAlign = 'left';
  const beat = playheadBeat(scene, scene);
  for (let i = 0; i < sung.length; i++) {
    const note = sung[i]!;
    const x = beatToX(view, note.startBeat);
    if (x > view.width) break;
    const end = note.startBeat + note.duration;
    const width = (Math.min(end, sung[i + 1]?.startBeat ?? end) - note.startBeat) * view.zoom;
    if (width < 8 || x + width < 0) continue;
    ctx.fillStyle = beat >= note.startBeat && beat < end ? theme.ruler.now : theme.ruler.label;
    ctx.fillText(note.syllable, x + 2, top + height / 2 + 4, width - 4);
  }
}

/** Small ticks between two labels of the ruler. */
const TICKS = 5;

function drawRuler(ctx: Context, { editor, view, theme: { ruler, fonts } }: Scene): void {
  const top = rulerTop(view);
  const bottom = top + view.sizes.ruler;
  ctx.fillStyle = ruler.background;
  ctx.fillRect(0, top, view.width, view.sizes.ruler);
  drawLevel(ctx, top, view.width, ruler.line, 1);
  const step = rulerStep(editor.chart.bpm, view.zoom);
  const tick = step / TICKS;
  const last = Math.floor(msAt(editor, xToBeat(view, view.width)) / 1000 / tick);
  // From the label before the left edge: its end may be seen
  const first = Math.floor(msAt(editor, xToBeat(view, 0)) / 1000 / step) * TICKS;
  ctx.fillStyle = ruler.tick;
  for (let i = Math.max(0, first); i <= last; i++) {
    const high = i % TICKS ? 3 : 8;
    ctx.fillRect(beatToX(view, beatAt(editor, i * tick * 1000)), bottom - high, 1, high);
  }
  for (let i = Math.max(0, first); i <= last; i += TICKS) {
    drawText(ctx, formatRuler(i * tick, step), beatToX(view, beatAt(editor, i * tick * 1000)) + 4, top + 12, fonts.label, ruler.label);
  }
}

// ──── Over the notes ────

/** How thick the range is on the ruler. */
const RANGE_PX = 3;

/** The loop, or what I and O have marked while nothing is looped: a bar at the foot of the ruler with a bracket at each marked end. */
function drawRange(ctx: Context, { editor, view, theme }: Scene): void {
  const { loop, range } = editor;
  const shown = loop ?? rangeBeats(editor);
  if (!shown) return;
  const left = beatToX(view, shown.startBeat);
  const right = beatToX(view, shown.endBeat);
  if (right < 0 || left > view.width) return;
  const color = loop ? theme.loop.line : theme.loop.off;
  const top = rulerTop(view);
  const foot = top + view.sizes.ruler;
  const [from, to] = [Math.max(0, left), Math.min(view.width, right)];
  ctx.fillStyle = color;
  ctx.globalAlpha = loop ? theme.loop.area : theme.loop.offArea;
  ctx.fillRect(from, notesTop(view), to - from, guideBottom(view) - notesTop(view));
  ctx.globalAlpha = 1;
  ctx.fillRect(from, foot - RANGE_PX, to - from, RANGE_PX);
  for (const [x, inwards, isMarked] of [[left, 1, loop || range?.inBeat != null], [right, -1, loop || range?.outBeat != null]] as const) {
    if (!isMarked || x < -8 || x > view.width + 8) continue;
    // The loop's ends can be held at any height
    if (loop) drawUpright(ctx, x, notesTop(view), guideBottom(view), color, 1);
    ctx.fillStyle = color;
    ctx.fillRect(inwards > 0 ? x : x - RANGE_PX, foot - 14, RANGE_PX, 14);
    ctx.fillRect(inwards > 0 ? x : x - 8, foot - 14, 8, RANGE_PX);
  }
}

/** A faint line under the mouse, so its moment can be read on the ruler. What a click would pick, paste or cut has a line of its own. */
function drawHover(ctx: Context, { editor, view, gesture, pointer, blade, playing, theme }: Scene): void {
  if (blade && !playing && pointer && pointer.y >= notesTop(view)) return;
  if (gesture || !pointer || editor.pickMode || editor.clipboard || pointer.x < 0 || pointer.x > view.width) return;
  drawUpright(ctx, Math.round(pointer.x) + 0.5, view.sizes.markers, guideBottom(view), theme.playhead.hover, 1);
}

/** Width of a letter of `fonts.time`, and what is free beside the text. */
const BUBBLE = { letter: 7.3, margin: 7, height: 19 } as const;

/** With a handle on the ruler; while it is dragged its time stands there. */
function drawPlayhead(ctx: Context, scene: Scene): void {
  const { view, gesture, playheadMs, theme: { playhead, fonts } } = scene;
  const x = beatToX(view, playheadBeat(scene, scene));
  if (x < -60 || x > view.width + 60) return;
  drawUpright(ctx, x, 0, guideBottom(view), playhead.line, 1.5);
  const top = rulerTop(view) - 1;
  ctx.fillStyle = playhead.line;
  ctx.beginPath();
  if (gesture?.kind !== 'playhead') {
    ctx.moveTo(x - 6, top);
    ctx.lineTo(x + 6, top);
    ctx.lineTo(x + 6, top + 8);
    ctx.lineTo(x, top + 15);
    ctx.lineTo(x - 6, top + 8);
    ctx.closePath();
    ctx.fill();
    return;
  }
  const time = formatTime(playheadMs / 1000);
  const width = time.length * BUBBLE.letter + 2 * BUBBLE.margin;
  const left = clamp(x - width / 2, 0, Math.max(0, view.width - width));
  const over = Math.max(1, top - 8);
  ctx.roundRect(left, over, width, BUBBLE.height, 5);
  ctx.fill();
  drawText(ctx, time, left + width / 2, over + 13.5, fonts.time, playhead.text, 'center');
}

/** The rubber band. */
function drawBox(ctx: Context, { view, gesture, pointer, theme: { box } }: Scene): void {
  if (gesture?.kind !== 'box' || !pointer) return;
  const x = beatToX(view, gesture.beat);
  const y = pitchToY(view, gesture.pitch);
  ctx.fillStyle = box.line;
  ctx.globalAlpha = box.area;
  ctx.fillRect(x, y, pointer.x - x, pointer.y - y);
  ctx.globalAlpha = 1;
  ctx.strokeStyle = box.line;
  ctx.lineWidth = 1;
  ctx.setLineDash(PICK_DASH);
  ctx.strokeRect(x, y, pointer.x - x, pointer.y - y);
  ctx.setLineDash(NO_DASH);
}

function drawFlags(ctx: Context, { editor: { flags, selection }, view, theme }: Scene): void {
  const top = notesTop(view);
  const bottom = notesBottom(view);
  for (const { id, beat } of flags) {
    const x = beatToX(view, beat);
    if (x < -10 || x > view.width + 10) continue;
    const selected = selection.kind === 'flag' && selection.id === id;
    const color = selected ? theme.flagSelected : theme.flag;
    const size = selected ? 8 : 6;
    drawUpright(ctx, x, top, bottom, color, selected ? 3.5 : 2.5, selected ? FLAG_DASH_SELECTED : FLAG_DASH);
    drawDiamond(ctx, x, (top + bottom) / 2, size, color);
    if (selected) drawText(ctx, `flag @${beat}`, x, (top + bottom) / 2 - size - 4, theme.fonts.small, color, 'center');
  }
}
