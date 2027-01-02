/** What the tools show over everything: the line something has snapped to, and where the blade cuts. */
import { cutAt } from './hit.ts';
import type { Scene } from './scene.ts';
import { drawUpright } from './shapes.ts';
import { beatToX, guideBottom, notesTop } from './viewport.ts';

type Context = CanvasRenderingContext2D;

const BLADE_DASH = [5, 3];

export function drawSnap(ctx: Context, { view, gesture, theme }: Scene): void {
  if (gesture?.snapped == null) return;
  drawUpright(ctx, beatToX(view, gesture.snapped), notesTop(view), guideBottom(view), theme.snap, 1);
}

/** On a note at the beat it would be cut at; elsewhere the line is faint and only goes along with the pointer. */
export function drawBlade(ctx: Context, scene: Scene): void {
  const { view, pointer, gesture, editor, theme } = scene;
  if (!scene.blade || !pointer || gesture || scene.playing || editor.pickMode || pointer.y < notesTop(view)) return;
  const cut = cutAt(scene, scene, pointer);
  ctx.globalAlpha = cut ? 1 : 0.4;
  drawUpright(ctx, cut ? beatToX(view, cut.beat) : pointer.x, notesTop(view), guideBottom(view), theme.blade, cut ? 1.5 : 1, BLADE_DASH);
  ctx.globalAlpha = 1;
}
