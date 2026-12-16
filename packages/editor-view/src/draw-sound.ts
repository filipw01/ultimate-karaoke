/** What is heard and sung: the waveform with the cleanup ranges, the pitch lines, the voice on the notes. */
import { endOf } from '@uk/editor-model';
import type { Scene } from './scene.ts';
import { drawLevel } from './shapes.ts';
import type { SungColors } from './theme.ts';
import { firstFrom, inOctaveOf, peakBetween } from './tracks.ts';
import type { PitchTrack } from './tracks.ts';
import { beatToX, noteHeight, notesTop, pitchToY, rulerTop, xToBeat } from './viewport.ts';

type Context = CanvasRenderingContext2D;

const beatOfMs = ({ editor: { chart } }: Scene, ms: number): number => (ms - chart.gapMs) * chart.bpm / 15000;
const msOfX = ({ editor: { chart }, view }: Scene, x: number): number => chart.gapMs + xToBeat(view, x) * 15000 / chart.bpm;
const msToX = (scene: Scene, ms: number): number => beatToX(scene.view, beatOfMs(scene, ms));

export function drawWaveform(ctx: Context, scene: Scene): void {
  const { view, theme: { waveform: colors }, peaks, edited } = scene;
  if (!view.waveform) return;
  const height = notesTop(view);
  ctx.fillStyle = colors.background;
  ctx.fillRect(0, 0, view.width, height);
  if (peaks?.values.length) {
    ctx.fillStyle = edited ? colors.edited : colors.vocals;
    ctx.globalAlpha = colors.opacity;
    ctx.beginPath();
    for (let x = 0; x < view.width; x++) {
      const half = peakBetween(peaks, msOfX(scene, x - 0.5) / 1000, msOfX(scene, x + 0.5) / 1000) * height / 2;
      if (half > 0) ctx.rect(x, height / 2 - half, 1, half * 2);
    }
    ctx.fill();
    ctx.globalAlpha = 1;
  }
  drawLevel(ctx, height, view.width, colors.line, 1);
}

export function drawCleanup(ctx: Context, scene: Scene): void {
  const { editor, view, theme: { cleanup: colors }, recording } = scene;
  if (!view.waveform) return;
  const height = notesTop(view);
  const { selection } = editor;
  for (const range of editor.chart.cleanup) {
    const left = msToX(scene, range.startMs);
    const right = msToX(scene, range.endMs);
    if (right < 0 || left > view.width) continue;
    const selected = selection.kind === 'cleanup' && selection.id === range.id;
    ctx.fillStyle = recording?.id === range.id ? (recording.running ? colors.recording : colors.armed)
      : range.recorded ? (selected ? colors.recordedSelected : colors.recorded)
        : selected ? colors.mutedSelected : colors.muted;
    ctx.fillRect(left, 0, right - left, height);
    ctx.fillStyle = range.recorded ? colors.recordedEdge : colors.mutedEdge;
    ctx.fillRect(left - 1, 0, 2, height);
    ctx.fillRect(right - 1, 0, 2, height);
  }
}

/** A pitch as it was sung, a small dash for each moment. */
export function drawPitchLine(ctx: Context, scene: Scene, { timesMs, pitches }: PitchTrack, color: string): void {
  const { view } = scene;
  const height = Math.max(2, noteHeight(view) * 0.3);
  const last = msOfX(scene, view.width);
  ctx.fillStyle = color;
  for (let i = firstFrom(timesMs, msOfX(scene, -2)); i < timesMs.length && timesMs[i]! <= last; i++) {
    const y = pitchToY(view, pitches[i]!);
    if (y >= notesTop(view) && y <= rulerTop(view)) ctx.fillRect(msToX(scene, timesMs[i]!), y - height / 2, 2, height);
  }
}

export function drawDots(ctx: Context, scene: Scene, { timesMs, pitches }: PitchTrack, color: string): void {
  const { view } = scene;
  const last = msOfX(scene, view.width + 2);
  ctx.fillStyle = color;
  ctx.beginPath();
  for (let i = firstFrom(timesMs, msOfX(scene, -2)); i < timesMs.length && timesMs[i]! <= last; i++) {
    const y = pitchToY(view, pitches[i]!);
    if (!(y >= notesTop(view) && y <= rulerTop(view))) continue;
    const x = msToX(scene, timesMs[i]!);
    ctx.moveTo(x + 1.5, y);
    ctx.arc(x, y, 1.5, 0, Math.PI * 2);
  }
  ctx.fill();
}

/**
 * A voice against the active singer's notes: a hit lies on the note, a miss at the pitch that was sung, in the octave
 * nearest to the note. `between`: also what is sung between the notes.
 */
export function drawSung(
  ctx: Context, scene: Scene, { timesMs, pitches, stepMs }: PitchTrack, colors: SungColors, tolerance: number, between: boolean,
): void {
  const { view, arranged: { sung } } = scene;
  const last = msOfX(scene, view.width);
  let index = 0; // of the note sung at the moment, or the next one
  // Moments that look the same are one block
  let color = '';
  let row = 0;
  let fromMs = 0;
  let toMs = -Infinity;
  for (let i = firstFrom(timesMs, msOfX(scene, 0) - stepMs); i < timesMs.length && timesMs[i]! <= last; i++) {
    const ms = timesMs[i]!;
    const pitch = pitches[i]!;
    if (Number.isNaN(pitch)) continue;
    const beat = beatOfMs(scene, ms);
    while (index < sung.length && endOf(sung[index]!) <= beat) index++;
    const note = sung[index] ?? sung.at(-1);
    if (!note) return;
    const inside = beat >= note.startBeat && beat < endOf(note);
    if (!inside && !between) continue;
    const heard = Math.round(inOctaveOf(pitch, note.pitch));
    const hit = inside && Math.abs(heard - note.pitch) <= tolerance;
    const nextColor = !hit ? colors.miss : note.isGolden ? colors.golden : note.isRap ? colors.rap : colors.normal;
    const nextRow = hit ? note.pitch : heard;
    if (nextColor !== color || nextRow !== row || ms - toMs > stepMs / 2) {
      drawBlock(ctx, scene, color, row, fromMs, toMs);
      color = nextColor;
      row = nextRow;
      fromMs = ms;
    }
    toMs = ms + stepMs;
  }
  drawBlock(ctx, scene, color, row, fromMs, toMs);
}

function drawBlock(ctx: Context, scene: Scene, color: string, row: number, fromMs: number, toMs: number): void {
  const y = pitchToY(scene.view, row);
  if (!color || y < notesTop(scene.view) || y > rulerTop(scene.view)) return;
  const x = msToX(scene, fromMs);
  const height = noteHeight(scene.view);
  ctx.fillStyle = color;
  ctx.fillRect(x, y - height / 2, Math.max(2, msToX(scene, toMs) - x), height);
}
