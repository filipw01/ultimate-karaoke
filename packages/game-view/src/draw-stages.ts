/** The screens before and after a song: start view, "get ready", countdown, scores, sync test. Sizes as for a 1080p screen. */
import { START_SPEED } from './core.ts';
import { fit } from './draw-lane.ts';
import { drawBadge } from './marks.ts';
import { LINE_HEIGHT, drawText as drawPlain, widthOf } from './painter.ts';
import type { Context, Painter, Picture, Weight } from './painter.ts';
import type { GameScreen } from './screen.ts';
import type { ScreenPlayer } from './messages.ts';
import type { Rect } from './layout.ts';
import { PAIRS_FROM } from './rows.ts';
import { speedText, syncFlashOn } from './timing.ts';

export type { Picture } from './painter.ts';

/** The canvas in pixels of the layout. `scale`: device pixels each of them has. */
export interface Area { readonly width: number; readonly height: number; readonly scale: number }

export type Translate = (key: string) => string;

/** A language file's text with its one value: "Stopped at {0:m\:ss}". */
export const fillIn = (text: string, value: string | number): string => text.replace(/\{0(:[^}]*)?\}/g, () => `${value}`);

/** Text over pictures: with a soft shadow, as all text on these screens. */
function drawText(
  painter: Painter, area: Area, text: string, x: number, top: number, size: number, weight: Weight, alpha = 1,
  align: 'left' | 'center' | 'right' = 'center', color = painter.theme.text, maxWidth?: number,
): void {
  const { ctx } = painter;
  ctx.globalAlpha = alpha;
  ctx.shadowColor = 'rgba(0, 0, 0, 0.85)';
  ctx.shadowBlur = 10 * area.scale;
  ctx.shadowOffsetY = 2 * area.scale;
  drawPlain(painter, text, x, top, size, weight, color, align, maxWidth);
  ctx.shadowColor = 'transparent';
  ctx.shadowBlur = 0;
  ctx.shadowOffsetY = 0;
  ctx.globalAlpha = 1;
}

/** Fills the area, cut where it does not fit. */
export function drawCovering(ctx: Context, { image, width, height }: Picture, area: Area, alpha: number): void {
  const zoom = Math.max(area.width / width, area.height / height);
  ctx.globalAlpha = alpha;
  ctx.drawImage(image, (area.width - width * zoom) / 2, (area.height - height * zoom) / 2, width * zoom, height * zoom);
  ctx.globalAlpha = 1;
}

/** Things below each other, in the middle of the screen. */
interface Item { readonly height: number; readonly draw: (top: number) => void }

/** `afterFirst`: more room below the first thing. */
function stack(items: readonly Item[], spacing: number, area: Area, afterFirst = spacing): void {
  const height = items.reduce((sum, item) => sum + item.height, spacing * (items.length - 1) + afterFirst - spacing);
  let top = (area.height - height) / 2;
  items.forEach((item, i) => {
    item.draw(top);
    top += item.height + (i ? spacing : afterFirst);
  });
}

/** Lines no wider than `room`. Breaks at spaces, or between letters where a word is too wide. */
export function wrapText(text: string, room: number, width: (text: string) => number): string[] {
  const lines: string[] = [];
  let line = '';
  for (const word of text.split(/(?<=\s)/u)) {
    if (width((line + word).trimEnd()) <= room) {
      line += word;
      continue;
    }
    if (line) lines.push(line.trimEnd());
    line = '';
    if (width(word.trimEnd()) <= room) {
      line = word;
      continue;
    }
    for (const letter of word) {
      if (line && width(line + letter) > room) {
        lines.push(line);
        line = '';
      }
      line += letter;
    }
  }
  return [...lines, line.trimEnd()].filter(Boolean);
}

const textItem = (painter: Painter, area: Area, text: string, size: number, weight: Weight, alpha = 1): Item => {
  const lines = wrapText(text, area.width - 48, part => widthOf(painter, part, size, weight));
  return {
    height: Math.max(1, lines.length) * size * LINE_HEIGHT,
    draw: top => lines.forEach((line, i) => drawText(painter, area, line, area.width / 2, top + i * size * LINE_HEIGHT, size, weight, alpha)),
  };
};

const CHIP_HEIGHT = 56;
/** So many in a row from five microphones on. */
const CHIPS = 4;

/** The widest there may be so that all fit in `room`: only those that are wider give way. */
export function widest(widths: readonly number[], room: number): number {
  let left = room;
  const sorted = widths.toSorted((a, b) => a - b);
  for (const [i, width] of sorted.entries()) {
    const share = left / (sorted.length - i);
    if (width > share) return share;
    left -= width;
  }
  return Infinity;
}

/** The same marks as on the lanes. Leave room for the guest code. */
function chipsItem(p: Painter, area: Area, players: readonly ScreenPlayer[], isMany: boolean): Item {
  const { ctx } = p;
  const whole = players.map(player => widthOf(p, player.name, 24, 700) + 82);
  const room = area.width - 80 - 14 * players.length;
  const max = isMany ? widest(whole, room) : (area.width - 80) / players.length - 14;
  const widths = whole.map(width => Math.min(max, width));
  return {
    height: CHIP_HEIGHT + 22,
    draw: y => {
      let x = (area.width - widths.reduce((a, b) => a + b, 14 * (players.length - 1))) / 2;
      players.forEach(({ color, mark, name, phone }, i) => {
        const w = widths[i]!;
        ctx.fillStyle = '#09071bc9';
        ctx.beginPath();
        ctx.roundRect(x, y + 22, w, CHIP_HEIGHT, CHIP_HEIGHT / 2);
        ctx.fill();
        drawBadge(p, x + 29, y + 50, 26, color, mark, 0, phone);
        drawPlain(p, fit(p, name, 24, 700, w - 76), x + 55, y + 35, 24, 700, '#ffffff');
        x += w + 14;
      });
    },
  };
}

function title(p: Painter, area: Area, text: string, size: number): Item {
  const room = area.width - 80;
  const lines = wrapText(text, room, part => widthOf(p, part, size, 800));
  const shown = lines.length > 2 ? [lines[0]!, fit(p, lines.slice(1).join(' '), size, 800, room)] : lines;
  return { height: shown.length * size * LINE_HEIGHT, draw: top =>
    shown.forEach((s, i) => drawText(p, area, s, area.width / 2, top + i * size * LINE_HEIGHT, size, 800)) };
}

export function drawStart(p: Painter, screen: GameScreen, area: Area, appName: string, logo: Picture | null): void {
  const { display } = screen;
  stack([
    ...(logo ? [{ height: 128, draw: (top: number) => {
      p.ctx.save();
      p.ctx.beginPath();
      p.ctx.roundRect(area.width / 2 - 64, top, 128, 128, 30);
      p.ctx.clip();
      p.ctx.drawImage(logo.image, area.width / 2 - 64, top, 128, 128);
      p.ctx.restore();
    } }] : []),
    title(p, area, appName, 76),
    ...(display.players.length < PAIRS_FROM ? [display.players] : [display.players.slice(0, CHIPS), display.players.slice(CHIPS)])
      .filter(row => row.length).map(row => chipsItem(p, area, row, display.players.length >= PAIRS_FROM)),
  ], 18, area);
}

function dial(p: Painter, area: Area, count: number, y: number, radius: number) {
  const { ctx } = p;
  const x = area.width / 2;
  ctx.save();
  ctx.beginPath();
  ctx.arc(x, y, radius, 0, Math.PI * 2);
  ctx.fillStyle = '#0d0b1aa8';
  ctx.fill();
  ctx.strokeStyle = '#ffffff30';
  ctx.lineWidth = 10;
  ctx.stroke();
  ctx.beginPath();
  ctx.arc(x, y, radius, -Math.PI / 2, -Math.PI / 2 + 2 * Math.PI * count / 3);
  ctx.strokeStyle = p.theme.golden;
  ctx.lineCap = 'round';
  ctx.stroke();
  ctx.restore();
  drawPlain(p, String(count), x, y - radius * 0.79, radius * 1.3, 800, '#fff', 'center');
}

export function drawCountdown(p: Painter, screen: GameScreen, area: Area): void {
  const info = screen.song?.info;
  dial(p, area, screen.stage.countdown, area.height / 2 - 36, 166);
  const caption = [info?.title, info?.artist].filter(Boolean).join(' · ');
  if (caption) drawText(p, area, fit(p, caption, 37, 700, area.width - 96), area.width / 2, area.height / 2 + 190, 37, 700);
}

export function drawSpeedDrop(p: Painter, count: number, area: Area, t: Translate): void {
  const { ctx } = p;
  const text = fillIn(t('display.speed_drop'), speedText(START_SPEED));
  const width = widthOf(p, text, 20, 700) + 72;
  const x = (area.width - width) / 2;
  ctx.beginPath();
  ctx.roundRect(x, 1, width, 30, 15);
  ctx.fillStyle = '#0d0b1aee';
  ctx.fill();
  drawPlain(p, String(count), x + 20, 1, 24, 800, p.theme.golden);
  drawPlain(p, text, x + 50, 3, 20, 700, '#fff');
}

export function drawPaused(p: Painter, area: Area, t: Translate): void {
  const { ctx } = p;
  ctx.fillStyle = '#0d0b1ac4';
  ctx.fillRect(0, 0, area.width, area.height);
  ctx.fillStyle = p.theme.golden;
  for (const offset of [-34, 10]) {
    ctx.beginPath();
    ctx.roundRect(area.width / 2 + offset, area.height / 2 - 106, 24, 80, 12);
    ctx.fill();
  }
  stack([textItem(p, area, t('display.paused'), 80, 800)], 0, { ...area, height: area.height + 94 });
}

// ──── Songbook ────

const QR_SIZE = 240;
/** A code's colours: a soft warm light and a very dark plum, not to dazzle a dark room. Dark on light, or some phones cannot read it. */
export const CODE_LIGHT = '#f2e3c8';
export const CODE_DARK = '#1a1020';

/** Every module is a whole number of device pixels: phones could not read blurred edges. */
export function drawQr(ctx: Context, qr: readonly (readonly boolean[])[], left: number, top: number, size: number, scale: number): void {
  const snap = (value: number) => Math.round(value * scale) / scale;
  const cell = Math.max(1, Math.floor((size * scale) / qr.length)) / scale;
  const [x, y] = [snap(left + (size - cell * qr.length) / 2), snap(top + (size - cell * qr.length) / 2)];
  ctx.fillStyle = CODE_LIGHT;
  ctx.beginPath();
  ctx.roundRect(left, top, size, size, 8);
  ctx.fill();
  ctx.fillStyle = CODE_DARK;
  ctx.beginPath();
  qr.forEach((row, r) => row.forEach((dark, c) => {
    if (dark) ctx.rect(x + c * cell, y + r * cell, cell, cell);
  }));
  ctx.fill();
}

const CODE_LINE = 20 * LINE_HEIGHT;

/** The box with the code and its name, at the bottom right. */
export function codeBox(screen: GameScreen, area: Area): Rect {
  const height = 32 + QR_SIZE + (8 + CODE_LINE) * (screen.display.songbook?.pin ? 2 : 1);
  const width = 32 + QR_SIZE;
  return { x: area.width - 32 - width, y: area.height - 56 - height, width, height };
}

export function drawSongbook(painter: Painter, screen: GameScreen, area: Area, t: Translate): void {
  const { songbook } = screen.display;
  if (!songbook) return;
  const { ctx } = painter;
  const { x, y, width, height } = codeBox(screen, area);
  ctx.fillStyle = '#100d22ec';
  ctx.beginPath();
  ctx.roundRect(x, y, width, height, 28);
  ctx.fill();
  drawQr(ctx, songbook.qr, x + 16, y + 16, QR_SIZE, area.scale);
  const top = y + 16 + QR_SIZE + 8;
  drawText(painter, area, t('display.songbook'), x + width / 2, top, 20, 600);
  if (songbook.pin) drawText(painter, area, fillIn(t('display.pin'), songbook.pin), x + width / 2, top + CODE_LINE + 8, 20, 700);
}

// ──── Sync test ────

export function drawSyncTest(painter: Painter, screen: GameScreen, area: Area, nowCoreSec: number, t: Translate): void {
  const { ctx, theme } = painter;
  const test = screen.syncTest;
  if (!test) return;
  drawBackdrop(ctx, area);
  ctx.beginPath();
  ctx.arc(area.width / 2, area.height / 2, Math.min(area.width, area.height) * 0.22, 0, Math.PI * 2);
  ctx.lineWidth = 5;
  ctx.strokeStyle = '#ffffff50';
  ctx.stroke();
  if (test.firstClickCoreSec !== null && syncFlashOn(nowCoreSec - test.firstClickCoreSec, test.latencyMs)) {
    ctx.fillStyle = theme.text;
    ctx.beginPath();
    ctx.arc(area.width / 2, area.height / 2, Math.min(area.width, area.height) * 0.22, 0, 2 * Math.PI);
    ctx.fill();
  }
  const text = textItem(painter, area, t('display.test_sync_move_latency'), 24, 600);
  text.draw(area.height - 64 - text.height);
}

/** The result drawing's violet and blue when there is no cover. */
export function drawBackdrop(ctx: Context, { width, height }: Pick<Area, 'width' | 'height'>) {
  ctx.fillStyle = '#0d0b1a';
  ctx.fillRect(0, 0, width, height);
  for (const [x, y, radius, color] of [[width * 0.45, 0, height, '#572a93'], [width, height, height * 0.83, '#095578']] as const) {
    const glow = ctx.createRadialGradient(x, y, 0, x, y, radius);
    glow.addColorStop(0, color);
    glow.addColorStop(1, color + '00');
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, width, height);
  }
}
