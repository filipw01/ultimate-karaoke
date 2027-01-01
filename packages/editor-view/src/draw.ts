/**
 * One frame of the editor's canvas. Nothing is kept between two frames: the app calls this when something changed, and for
 * every animation frame while the song plays.
 */
import { beatAt, metronomeIntervals, msAt, snapTo } from '@uk/editor-model';
import type { PickMode } from '@uk/editor-model';
import { drawNotes, drawPaste } from './draw-notes.ts';
import { drawCleanup, drawDots, drawPitchLine, drawSung, drawWaveform } from './draw-sound.ts';
import { drawBlade, drawSnap } from './draw-tools.ts';
import { hitAt, picked } from './hit.ts';
import type { Scene } from './scene.ts';
import { NO_DASH, drawDiamond, drawLevel, drawText, drawTriangle, drawUpright } from './shapes.ts';
import { markersShown, playheadBeat, shownDownbeat } from './stage.ts';
import {
  beatToX, formatTime, guideBottom, notesBottom, notesTop, pitchName, pitchToY, rulerStep, rulerTop, stepOf, xToBeat,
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

  drawLoop(ctx, scene);
  drawPlayhead(ctx, scene);
  drawPaste(ctx, scene);
  drawBox(ctx, scene);
  drawFlags(ctx, scene);
  drawSnap(ctx, scene);
  drawBlade(ctx, scene);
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

/** The measures, beats and their halves, counted from the downbeat; close up every UltraStar beat. */
function drawGrid(ctx: Context, scene: Scene): void {
  const { editor, view, metronome, theme: { grid } } = scene;
  const { measure, click } = metronomeIntervals(editor.chart);
  if (view.zoom >= FINE_ZOOM) drawBeats(ctx, scene, 1, click / 2, grid.single, 0.3);
  drawBeats(ctx, scene, click / 2, click, grid.half, 0.5);
  drawBeats(ctx, scene, click, measure, metronome ? grid.beatClicked : grid.beat, 1);
  drawBeats(ctx, scene, measure, Infinity, metronome ? grid.measureClicked : grid.measure, 2);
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
    ctx.fillStyle = beat >= note.startBeat && beat < end ? theme.playhead.playing : theme.ruler.label;
    ctx.fillText(note.syllable, x + 2, top + height / 2 + 4, width - 4);
  }
}

function drawRuler(ctx: Context, { editor, view, theme: { ruler, fonts } }: Scene): void {
  const top = rulerTop(view);
  ctx.fillStyle = ruler.background;
  ctx.fillRect(0, top, view.width, view.sizes.ruler);
  drawLevel(ctx, top, view.width, ruler.line, 1);
  const step = rulerStep(editor.chart.bpm, view.zoom);
  const last = Math.floor(msAt(editor, xToBeat(view, view.width)) / 1000 / step);
  for (let i = Math.max(0, Math.ceil(msAt(editor, xToBeat(view, 0)) / 1000 / step)); i <= last; i++) {
    const x = beatToX(view, beatAt(editor, i * step * 1000));
    drawUpright(ctx, x, top, top + 5, ruler.tick, 1);
    drawText(ctx, formatTime(i * step), x, top + 16, fonts.label, ruler.label, 'center');
  }
}

// ──── Over the notes ────

function drawLoop(ctx: Context, { editor: { loop }, view, theme }: Scene): void {
  if (!loop) return;
  const { line: color, area, ruler } = theme.loop;
  const left = beatToX(view, loop.startBeat);
  const right = beatToX(view, loop.endBeat);
  if (right < 0 || left > view.width) return;
  const bottom = guideBottom(view);
  ctx.fillStyle = color;
  ctx.globalAlpha = area;
  ctx.fillRect(left, 0, right - left, bottom);
  ctx.globalAlpha = ruler;
  ctx.fillRect(left, rulerTop(view), right - left, view.sizes.ruler);
  ctx.globalAlpha = 1;
  drawUpright(ctx, left, 0, bottom, color, 2);
  drawUpright(ctx, right, 0, bottom, color, 2);
  // Handles that point inwards, at the top and on the ruler
  const size = 8;
  const { height } = view;
  drawTriangle(ctx, left, 0, left + size, size, left, size * 2, color);
  drawTriangle(ctx, right, 0, right - size, size, right, size * 2, color);
  drawTriangle(ctx, left, height, left + size, height - size, left, height - size * 2, color);
  drawTriangle(ctx, right, height, right - size, height - size, right, height - size * 2, color);
  drawText(ctx, 'LOOP', (left + right) / 2, view.sizes.workshopLyrics ? 12 : bottom + 16, theme.fonts.loop, color, 'center');
}

/** While the song doesn't play, with handles to drag it. */
function drawPlayhead(ctx: Context, scene: Scene): void {
  const { view, playing, theme: { playhead } } = scene;
  const x = beatToX(view, playheadBeat(scene, scene));
  if (x < -8 || x > view.width + 8) return;
  drawUpright(ctx, x, 0, guideBottom(view), playing ? playhead.playing : playhead.paused, 2);
  if (playing) return;
  drawTriangle(ctx, x - 7, 0, x + 7, 0, x, 10.5, playhead.paused);
  drawTriangle(ctx, x - 7, view.height, x + 7, view.height, x, view.height - 10.5, playhead.paused);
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
