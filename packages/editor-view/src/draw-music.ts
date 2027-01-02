/** The music under the vocals, and the strips that folded tracks leave. */
import type { Scene } from './scene.ts';
import { drawPeaks } from './draw-sound.ts';
import { drawLevel } from './shapes.ts';

export function drawMusic(ctx: CanvasRenderingContext2D, scene: Scene): void {
  const { view, music, theme: { waveform: colors } } = scene;
  const { below = 0, height, width } = view;
  if (!view.sizes.workshopLyrics || !below) return;
  ctx.fillStyle = colors.background;
  ctx.fillRect(0, height - below, width, below);
  drawLevel(ctx, height - below, width, colors.line, 1);
  if (!music) return;
  const top = height - music.height;
  if (music.peaks?.values.length) drawPeaks(ctx, scene, music.peaks, { top: top + 2, height: music.height - 4, color: colors.music });
  drawLevel(ctx, top, width, colors.line, 1);
}
