/** What is heard and sung: the waveform with the cleanup ranges, the pitch lines, the voice on the notes. */
import { beatAt } from '@uk/editor-model';
import type { Scene } from './scene.ts';
import { drawLevel } from './shapes.ts';
import type { SungColors } from './theme.ts';
import { firstFrom, peakBetween } from './tracks.ts';
import type { Peaks, PitchTrack } from './tracks.ts';
import { sungBlocks } from './sung.ts';
import { beatToX, noteHeight, notesTop, pitchToY, notesBottom, waveTop, waveHeight, xToBeat } from './viewport.ts';

type Context = CanvasRenderingContext2D;

const msOfX = ({ editor: { chart }, view }: Scene, x: number): number => chart.gapMs + xToBeat(view, x) * 15000 / chart.bpm;
const msToX = (scene: Scene, ms: number): number => beatToX(scene.view, beatAt(scene.editor, ms));

export function drawWaveform(ctx: Context, scene: Scene): void {
  const { view, theme: { waveform: colors }, peaks, edited } = scene;
  if (!view.waveform) return;
  const top = waveTop(view);
  const height = waveHeight(view);
  ctx.fillStyle = colors.background;
  ctx.fillRect(0, top, view.width, height);
  if (peaks?.values.length) {
    drawPeaks(ctx, scene, peaks, { top, height, color: edited ? colors.edited : colors.vocals });
  }
  drawLevel(ctx, top || height, view.width, colors.line, 1);
}

/** The loudest moment of each pixel. */
export function drawPeaks(ctx: Context, scene: Scene, peaks: Peaks, { top, height, color }: { top: number; height: number; color: string }): void {
  ctx.fillStyle = color;
  ctx.globalAlpha = scene.theme.waveform.opacity;
  ctx.beginPath();
  for (let x = 0; x < scene.view.width; x++) {
    const half = peakBetween(peaks, msOfX(scene, x - 0.5) / 1000, msOfX(scene, x + 0.5) / 1000) * height / 2;
    if (half > 0) ctx.rect(x, top + height / 2 - half, 1, half * 2);
  }
  ctx.fill();
  ctx.globalAlpha = 1;
}

export function drawCleanup(ctx: Context, scene: Scene): void {
  const { editor, view, theme: { cleanup: colors }, recording } = scene;
  if (!view.waveform) return;
  const top = waveTop(view);
  const height = waveHeight(view);
  const { selection } = editor;
  for (const range of editor.chart.cleanup) {
    const left = msToX(scene, range.startMs);
    const right = msToX(scene, range.endMs);
    if (right < 0 || left > view.width) continue;
    const selected = selection.kind === 'cleanup' && selection.id === range.id;
    ctx.fillStyle = recording?.id === range.id ? (recording.running ? colors.recording : colors.armed)
      : range.recorded ? (selected ? colors.recordedSelected : colors.recorded)
        : selected ? colors.mutedSelected : colors.muted;
    ctx.fillRect(left, top, right - left, height);
    ctx.fillStyle = range.recorded ? colors.recordedEdge : colors.mutedEdge;
    ctx.fillRect(left - 1, top, 2, height);
    ctx.fillRect(right - 1, top, 2, height);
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
    if (y >= notesTop(view) && y <= notesBottom(view)) ctx.fillRect(msToX(scene, timesMs[i]!), y - height / 2, 2, height);
  }
}

export function drawDots(ctx: Context, scene: Scene, { timesMs, pitches }: PitchTrack, color: string): void {
  const { view } = scene;
  const last = msOfX(scene, view.width + 2);
  ctx.fillStyle = color;
  ctx.beginPath();
  for (let i = firstFrom(timesMs, msOfX(scene, -2)); i < timesMs.length && timesMs[i]! <= last; i++) {
    const y = pitchToY(view, pitches[i]!);
    if (!(y >= notesTop(view) && y <= notesBottom(view))) continue;
    const x = msToX(scene, timesMs[i]!);
    ctx.moveTo(x + 1.5, y);
    ctx.arc(x, y, 1.5, 0, Math.PI * 2);
  }
  ctx.fill();
}

/** A voice against the active singer's notes: a hit lies on the note, a miss at the pitch that was sung. */
export function drawSung(
  ctx: Context, scene: Scene, track: PitchTrack, colors: SungColors, tolerance: number, between: boolean,
): void {
  const { view, editor, arranged: { sung } } = scene;
  const height = noteHeight(view);
  const shown = { fromMs: msOfX(scene, 0), toMs: msOfX(scene, view.width) };
  for (const { pitch, fromMs, toMs, hit } of sungBlocks(editor, sung, track, { tolerance, between, ...shown })) {
    const y = pitchToY(view, pitch);
    if (y < notesTop(view) || y > notesBottom(view)) continue;
    const x = msToX(scene, fromMs);
    ctx.fillStyle = colors[hit ?? 'miss'];
    ctx.fillRect(x, y - height / 2, Math.max(2, msToX(scene, toMs) - x), height);
  }
}
