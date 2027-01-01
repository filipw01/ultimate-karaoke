/** The strip with the whole song. What only changes with the chart (`drawBarMarks`) is painted once and kept; the rest lies over it. */
import type { BarMarks, BarStretch } from './bar.ts';
import type { Theme } from './theme.ts';
import { peakBetween } from './tracks.ts';
import type { Peaks } from './tracks.ts';

type Context = CanvasRenderingContext2D;

export interface BarSize {
  readonly width: number;
  readonly height: number;
}

/** What is heard, along the strip: the song's moments at its left and right end. */
export interface BarSound {
  readonly peaks: Peaks;
  readonly edited: boolean;
  readonly fromMs: number;
  readonly toMs: number;
}

/** Free above and below the notes. */
const NOTES = { top: 6, bottom: 12, height: 2 } as const;

export function drawBarMarks(ctx: Context, { width, height }: BarSize, marks: BarMarks, sound: BarSound | null, theme: Theme): void {
  ctx.clearRect(0, 0, width, height);
  const fill = (color: string, { from, to }: BarStretch, top: number, high: number, least = 1.5) => {
    ctx.fillStyle = color;
    ctx.fillRect(from * width, top, Math.max(least, (to - from) * width), high);
  };
  const line = (color: string, at: number | null, wide = 1.5) => {
    if (at === null) return;
    ctx.fillStyle = color;
    ctx.fillRect(at * width - wide / 2, 0, wide, height);
  };
  if (sound) {
    const { peaks, edited, fromMs, toMs } = sound;
    const secondsPerPixel = (toMs - fromMs) / 1000 / width;
    ctx.globalAlpha = theme.strip.sound;
    ctx.fillStyle = edited ? theme.waveform.edited : theme.waveform.vocals;
    for (let x = 0; x < width; x++) {
      const from = fromMs / 1000 + x * secondsPerPixel;
      if (from + secondsPerPixel <= 0) continue;
      const loud = peakBetween(peaks, from, from + secondsPerPixel) * height * 0.45;
      if (loud > 0) ctx.fillRect(x, height - loud, 1, loud);
    }
    ctx.globalAlpha = 1;
  }
  const marked = marks.loop ?? marks.range;
  if (marked) {
    ctx.globalAlpha = 0.25;
    fill(marks.loop ? theme.loop.line : theme.loop.off, marked, 0, height);
    ctx.globalAlpha = 1;
  }
  const room = height - NOTES.top - NOTES.bottom;
  for (const note of marks.notes) fill(theme.singers[note.singer ?? 1], note, NOTES.top + (1 - note.high) * room, NOTES.height, 1.3);
  for (const range of marks.cleanup) fill(range.recorded ? theme.cleanup.recordedEdge : theme.cleanup.mutedEdge, range, 0, 3);
  for (const { at, singer } of marks.breaks) fill(singer ? theme.singers[singer] : theme.lineBreak, { from: at, to: at }, height - 7, 4, 1);
  for (const range of marks.doubts) fill(theme.doubt, range, height - 3, 3);
  for (const at of marks.flags) line(theme.flag, at);
  for (const at of marks.problems) line(theme.problem, at);
  for (const at of [marks.gap, marks.start, marks.end]) line(theme.gap, at);
}

/** Over the marks: what isn't on the screen is darker, a frame with its two holds around what is, and the playhead. `playhead`: 0 to 1. */
export function drawBarWindow(ctx: Context, { width, height }: BarSize, { from, to }: BarStretch, playhead: number, theme: Theme): void {
  const { shade, frame } = theme.strip;
  ctx.fillStyle = shade;
  ctx.fillRect(0, 0, from, height);
  ctx.fillRect(to, 0, width - to, height);
  ctx.strokeStyle = frame;
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.roundRect(from + 0.75, 0.75, to - from - 1.5, height - 1.5, 4);
  ctx.stroke();
  ctx.fillStyle = frame;
  ctx.fillRect(from, height / 2 - 7, 3, 14);
  ctx.fillRect(to - 3, height / 2 - 7, 3, 14);
  ctx.fillStyle = theme.playhead.line;
  ctx.fillRect(playhead * width - 0.75, 0, 1.5, height);
}
