/**
 * A microphone's mark tells two of one colour apart, also for the colour-blind: white stripes or dots on the colour, or a
 * hole in it. On the badge and on what the microphone sang.
 */
import type { MicMark, PlayerColor } from './core.ts';
import type { Painter } from './painter.ts';

/** The hole of a ring, in shares of the bar's height on each side. */
const RING_INSET = 0.3;
export const RING_HOLE = 'rgba(0, 0, 0, 0.6)';
/** On a light colour the stripes and dots are dark. */
const DARK_MARK = 'rgba(0, 0, 0, 0.55)';

/** What fills a sung bar: the colour, or a pattern of it with the mark. A ring is the colour, its hole drawn after. */
export function markFill(painter: Painter, color: PlayerColor, mark: MicMark): string | CanvasPattern {
  const paint = painter.players[color];
  if (mark === 'plain' || mark === 'ring') return paint.sung;
  const key = `${color} ${mark}`;
  let pattern = painter.marks.get(key);
  if (!pattern) {
    pattern = makePattern(painter, paint.color, paint.light ? DARK_MARK : painter.theme.text, mark);
    painter.marks.set(key, pattern);
  }
  return pattern;
}

/** The tile is as large as half a bar: stripes and dots stay visible on the smallest lanes. */
function makePattern(painter: Painter, color: string, on: string, mark: 'striped' | 'dotted'): CanvasPattern {
  const scale = painter.bar.scale || 1;
  const size = Math.max(8, Math.round(painter.bar.height * 0.45));
  const canvas = painter.createCanvas();
  canvas.width = canvas.height = Math.ceil(size * scale);
  const ctx = canvas.getContext('2d')!;
  ctx.scale(scale, scale);
  ctx.fillStyle = color;
  ctx.fillRect(0, 0, size, size);
  ctx.beginPath();
  if (mark === 'striped') {
    // Rising to the right, as in the drawing; lines a tile apart meet at its edges.
    for (const from of [-size, 0, size]) {
      ctx.moveTo(from, size);
      ctx.lineTo(from + size, 0);
    }
    ctx.strokeStyle = on;
    ctx.lineWidth = (0.38 * size) / Math.SQRT2;
    ctx.stroke();
  } else {
    ctx.arc(size / 2, size / 2, size * 0.2, 0, 2 * Math.PI);
    ctx.fillStyle = on;
    ctx.fill();
  }
  const pattern = painter.ctx.createPattern(canvas, 'repeat')!;
  if (scale !== 1 && typeof DOMMatrix !== 'undefined') pattern.setTransform(new DOMMatrix([1 / scale, 0, 0, 1 / scale, 0, 0]));
  return pattern;
}

/** The part of a sung bar that a ring leaves open. */
export const ringInset = (barHeight: number): number => barHeight * RING_INSET;

/** Dark, on every microphone's colour. */
const PHONE_DARK = '#1a1020';

/** The sign of a phone on its badge: solid, so that stripes and dots do not eat it; inside a ring, it fits the hole. */
function drawPhone(painter: Painter, x: number, y: number, size: number, color: PlayerColor, mark: MicMark): void {
  const { ctx } = painter;
  const paint = painter.players[color].color;
  const [body, glass, s] = mark === 'ring' ? [paint, PHONE_DARK, size * 0.7] : [PHONE_DARK, paint, size];
  ctx.fillStyle = body;
  ctx.beginPath();
  ctx.roundRect(x - 0.21 * s, y - 0.32 * s, 0.42 * s, 0.64 * s, 0.09 * s);
  ctx.fill();
  ctx.fillStyle = glass;
  ctx.beginPath();
  ctx.roundRect(x - 0.12 * s, y - 0.23 * s, 0.24 * s, 0.4 * s, 0.02 * s);
  ctx.fill();
}

/** The microphone's badge: a disc in its colour and mark, around a middle; a phone's with its sign. */
export function drawBadge(painter: Painter, x: number, y: number, size: number, color: PlayerColor, mark: MicMark, level: number, phone = false): void {
  const { ctx } = painter;
  const paint = painter.players[color];
  const radius = size / 2;
  if (level > 0.02) {
    // How loud the microphone hears its singer.
    ctx.beginPath();
    ctx.arc(x, y, radius * (1.15 + 0.45 * level), 0, 2 * Math.PI);
    ctx.fillStyle = paint.textGlow;
    ctx.fill();
  }
  ctx.beginPath();
  if (mark === 'ring') {
    const width = size * 0.24;
    ctx.arc(x, y, radius - width / 2, 0, 2 * Math.PI);
    ctx.strokeStyle = paint.color;
    ctx.lineWidth = width;
    ctx.stroke();
  } else {
    ctx.arc(x, y, radius, 0, 2 * Math.PI);
    ctx.fillStyle = mark === 'plain' ? paint.color : markFill(painter, color, mark);
    ctx.fill();
  }
  if (phone) drawPhone(painter, x, y, size, color, mark);
}
