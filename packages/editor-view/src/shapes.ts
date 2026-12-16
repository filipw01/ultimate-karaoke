/** Small shapes for the canvas. Each leaves no dashes and the normal opacity behind. */

type Context = CanvasRenderingContext2D;

export const NO_DASH: number[] = [];

/** A line from top to bottom. */
export function drawUpright(ctx: Context, x: number, top: number, bottom: number, color: string, width: number, dash = NO_DASH): void {
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  if (dash.length) ctx.setLineDash(dash);
  ctx.beginPath();
  ctx.moveTo(x, top);
  ctx.lineTo(x, bottom);
  ctx.stroke();
  if (dash.length) ctx.setLineDash(NO_DASH);
}

/** A line from left to right. */
export function drawLevel(ctx: Context, y: number, width: number, color: string, thickness: number): void {
  ctx.strokeStyle = color;
  ctx.lineWidth = thickness;
  ctx.beginPath();
  ctx.moveTo(0, y);
  ctx.lineTo(width, y);
  ctx.stroke();
}

export function drawDiamond(ctx: Context, x: number, y: number, size: number, color: string, border?: string): void {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.moveTo(x, y - size);
  ctx.lineTo(x + size, y);
  ctx.lineTo(x, y + size);
  ctx.lineTo(x - size, y);
  ctx.closePath();
  ctx.fill();
  if (border === undefined) return;
  ctx.strokeStyle = border;
  ctx.lineWidth = 1;
  ctx.stroke();
}

export function drawTriangle(
  ctx: Context, x1: number, y1: number, x2: number, y2: number, x3: number, y3: number, color: string,
): void {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.moveTo(x1, y1);
  ctx.lineTo(x2, y2);
  ctx.lineTo(x3, y3);
  ctx.closePath();
  ctx.fill();
}

export function drawText(
  ctx: Context, text: string, x: number, y: number, font: string, color: string, align: CanvasTextAlign = 'left',
): void {
  ctx.font = font;
  ctx.fillStyle = color;
  ctx.textAlign = align;
  ctx.fillText(text, x, y);
}
