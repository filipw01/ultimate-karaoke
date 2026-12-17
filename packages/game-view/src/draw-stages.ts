/** The screens before and after a song: start view, "get ready", countdown, scores, sync test. Sizes as for a 1080p screen. */
import { START_SPEED } from './core.ts';
import type { PlayerColor } from './core.ts';
import { starShower } from './effects.ts';
import { LINE_HEIGHT, drawText as drawPlain, widthOf, withStars } from './painter.ts';
import type { Context, Painter, Weight } from './painter.ts';
import type { GameScreen } from './screen.ts';
import { countedScore, percentText, scoreShare, showerSinceSec, trophyAlpha, winnerOf } from './score.ts';
import { withAlpha } from './theme.ts';
import { clockText, isSlowedOrFast, speedText, syncFlashOn } from './timing.ts';

/** A picture that is loaded. */
export interface Picture { readonly image: CanvasImageSource; readonly width: number; readonly height: number }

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

function stack(items: readonly Item[], spacing: number, area: Area): void {
  const height = items.reduce((sum, item) => sum + item.height, spacing * (items.length - 1));
  let top = (area.height - height) / 2;
  for (const item of items) {
    item.draw(top);
    top += item.height + spacing;
  }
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

const CHIP_TEXT = 20;
const CHIP_HEIGHT = CHIP_TEXT * LINE_HEIGHT + 16;
const CHIP_MARGIN = 24;

/** The players' names in their colours, side by side. */
function chipsItem(painter: Painter, area: Area, players: readonly { name: string; color: PlayerColor }[]): Item {
  const { ctx } = painter;
  return {
    height: CHIP_MARGIN + CHIP_HEIGHT,
    draw: top => {
      const widths = players.map(p => widthOf(painter, p.name, CHIP_TEXT, 600) + 48);
      let x = (area.width - widths.reduce((a, b) => a + b, 16 * (players.length - 1))) / 2;
      players.forEach((player, i) => {
        ctx.fillStyle = painter.players[player.color].color;
        ctx.beginPath();
        ctx.roundRect(x, top + CHIP_MARGIN, widths[i]!, CHIP_HEIGHT, CHIP_HEIGHT / 2);
        ctx.fill();
        drawPlain(painter, player.name, x + widths[i]! / 2, top + CHIP_MARGIN + 8, CHIP_TEXT, 600, '#000000', 'center');
        x += widths[i]! + 16;
      });
    },
  };
}

export function drawStart(painter: Painter, screen: GameScreen, area: Area, t: Translate, appName: string, logo: Picture | null): void {
  const { display } = screen;
  stack([
    ...(logo ? [{ height: 160, draw: (top: number) => painter.ctx.drawImage(logo.image, area.width / 2 - 80, top, 160, 160) }] : []),
    textItem(painter, area, appName, 64, 700),
    textItem(painter, area, fillIn(t('display.label'), display.number), 24, 600, 0.6),
    ...(display.players.length ? [chipsItem(painter, area, display.players)] : []),
  ], 16, area);
  if (display.windowHint) {
    drawText(painter, area, t('display.double_click_f_fullscreen'), area.width - 16, area.height - 16 - 14 * LINE_HEIGHT, 14, 600, 0.5, 'right');
  }
}

export function drawGetReady(painter: Painter, screen: GameScreen, area: Area, t: Translate): void {
  const { display, song } = screen;
  stack([
    textItem(painter, area, t('display.get_ready'), 24, 600, 0.7),
    textItem(painter, area, song?.info.title ?? '', 72, 700),
    textItem(painter, area, song?.info.artist ?? '', 40, 600, 0.8),
    ...(display.players.length ? [chipsItem(painter, area, display.players)] : []),
  ], 12, area);
}

export const drawCountdown = (painter: Painter, count: number, area: Area): void =>
  stack([textItem(painter, area, `${count}`, 240, 700)], 0, area);

/** Over the game, before the speed of a speed round falls back. */
export const drawSpeedDrop = (painter: Painter, count: number, area: Area, t: Translate): void =>
  stack([textItem(painter, area, `${count}`, 240, 700), textItem(painter, area, fillIn(t('display.speed_drop'), speedText(START_SPEED)), 40, 700)], 0, area);

export function drawPaused(painter: Painter, area: Area, t: Translate): void {
  painter.ctx.fillStyle = 'rgba(0, 0, 0, 0.533)';
  painter.ctx.fillRect(0, 0, area.width, area.height);
  stack([textItem(painter, area, t('display.paused'), 96, 700)], 0, area);
}

// ──── Songbook ────

const QR_SIZE = 240;

/** Every module is a whole number of device pixels: phones could not read blurred edges. */
export function drawQr(ctx: Context, qr: readonly (readonly boolean[])[], left: number, top: number, size: number, scale: number): void {
  const snap = (value: number) => Math.round(value * scale) / scale;
  const cell = Math.max(1, Math.floor((size * scale) / qr.length)) / scale;
  const [x, y] = [snap(left + (size - cell * qr.length) / 2), snap(top + (size - cell * qr.length) / 2)];
  ctx.fillStyle = '#ffffff';
  ctx.beginPath();
  ctx.roundRect(left, top, size, size, 8);
  ctx.fill();
  ctx.fillStyle = '#000000';
  ctx.beginPath();
  qr.forEach((row, r) => row.forEach((dark, c) => {
    if (dark) ctx.rect(x + c * cell, y + r * cell, cell, cell);
  }));
  ctx.fill();
}

/** The code with its name, at the bottom right. */
export function drawSongbook(painter: Painter, screen: GameScreen, area: Area, t: Translate): void {
  const { songbook } = screen.display;
  if (!songbook) return;
  const { ctx } = painter;
  const line = 20 * LINE_HEIGHT;
  const height = 32 + QR_SIZE + (8 + line) * (songbook.pin ? 2 : 1);
  const width = 32 + QR_SIZE;
  const [x, y] = [area.width - 32 - width, area.height - 56 - height];
  ctx.fillStyle = 'rgba(0, 0, 0, 0.8)';
  ctx.beginPath();
  ctx.roundRect(x, y, width, height, 16);
  ctx.fill();
  drawQr(ctx, songbook.qr, x + 16, y + 16, QR_SIZE, area.scale);
  const top = y + 16 + QR_SIZE + 8;
  drawText(painter, area, t('display.songbook'), x + width / 2, top, 20, 600);
  if (songbook.pin) drawText(painter, area, fillIn(t('display.pin'), songbook.pin), x + width / 2, top + line + 8, 20, 700);
}

// ──── Scores ────

const SCORE_WIDTH = 1100;
const NAME_SIZE = 40;
const DIFFICULTY_SIZE = 20;
const ROW_HEIGHT = (NAME_SIZE + DIFFICULTY_SIZE) * LINE_HEIGHT + 24;

export function drawScores(painter: Painter, screen: GameScreen, area: Area, nowCoreSec: number, t: Translate): void {
  const { ctx, theme } = painter;
  ctx.fillStyle = 'rgba(0, 0, 0, 0.667)';
  ctx.fillRect(0, 0, area.width, area.height);
  const { score } = screen;
  if (!score) return;
  const sinceSec = nowCoreSec - score.atCoreSec;
  const winner = winnerOf(score);
  if (winner && !screen.settings.reduceEffects) {
    withStars(painter, painter.players[winner.color].showerStar, put => starShower(area.width, area.height, showerSinceSec(score, sinceSec), put));
  }

  const note = [
    ...(score.stoppedAtSec === null ? [] : [fillIn(t('display.stopped_at'), clockText(score.stoppedAtSec))]),
    ...(isSlowedOrFast(score.speed) ? [fillIn(t('display.sung_at_speed'), speedText(score.speed))] : []),
    ...(score.skippedNotes ? [t('display.skipped_not_counted')] : []),
  ].join('  ·  ');
  const width = Math.min(SCORE_WIDTH, area.width - 96);
  const left = (area.width - width) / 2;
  const title = textItem(painter, area, screen.song?.info.title ?? '', 40, 700);
  const head: Item[] = note ? [title, textItem(painter, area, note, 20, 600, 0.7)] : [title];
  stack([
    {
      height: head.reduce((sum, item) => sum + item.height, 8 * (head.length - 1)),
      draw: top => void head.reduce((y, item) => (item.draw(y), y + item.height + 8), top),
    },
    {
      height: score.rows.length * ROW_HEIGHT,
      draw: top => score.rows.forEach((row, i) => {
        const middle = top + (i + 0.5) * ROW_HEIGHT;
        const { color } = painter.players[row.color];
        const counted = countedScore(row, sinceSec);
        const share = scoreShare(row, counted);
        const text = (value: string, x: number, size: number, weight: Weight, tint: string, align: 'left' | 'right', room: number, below = 0, alpha = 1) =>
          drawText(painter, area, value, x, middle + below - (size * LINE_HEIGHT) / 2, size, weight, alpha, align, tint, room);
        const trophy = trophyAlpha(score, row, sinceSec);
        if (trophy > 0) drawTrophy(ctx, left + 20, middle, theme.trophies[row.place - 1] ?? theme.text, trophy);
        text(row.name, left + 56, NAME_SIZE, 600, color, 'left', 252, (-DIFFICULTY_SIZE * LINE_HEIGHT) / 2);
        text(t(`difficulty.${row.difficulty}`), left + 56, DIFFICULTY_SIZE, 600, theme.text, 'left', 252, (NAME_SIZE * LINE_HEIGHT) / 2, 0.7);
        drawShare(ctx, left + 340, middle - 18, width - 340 - 366, 36, share, color, withAlpha(theme.text, 0.2));
        text(percentText(share), left + width - 200, 44, 700, color, 'right', 142);
        text(`${counted}`, left + width, 48, 700, theme.text, 'right', 192);
      }),
    },
  ], 24, area);
}

function drawShare(ctx: Context, x: number, y: number, width: number, height: number, share: number, color: string, track: string): void {
  for (const [part, fill] of [[1, track], [share, color]] as const) {
    if (part <= 0) continue;
    ctx.fillStyle = fill;
    ctx.beginPath();
    ctx.roundRect(x, y, width * part, height, height / 2);
    ctx.fill();
  }
}

/** A cup with two handles on a foot, 36 pixels high. */
function drawTrophy(ctx: Context, x: number, y: number, color: string, alpha: number): void {
  ctx.save();
  ctx.globalAlpha = alpha;
  ctx.translate(x, y);
  ctx.fillStyle = ctx.strokeStyle = color;
  ctx.lineWidth = 3.5;
  ctx.beginPath();
  ctx.moveTo(-9, -13);
  ctx.bezierCurveTo(-18, -13, -18, 0, -7, 1);
  ctx.moveTo(9, -13);
  ctx.bezierCurveTo(18, -13, 18, 0, 7, 1);
  ctx.stroke();
  ctx.beginPath();
  ctx.moveTo(-10, -17);
  ctx.lineTo(10, -17);
  ctx.bezierCurveTo(10, -4, 8, 4, 2, 6);
  ctx.lineTo(2, 13);
  ctx.lineTo(8, 13);
  ctx.lineTo(8, 17);
  ctx.lineTo(-8, 17);
  ctx.lineTo(-8, 13);
  ctx.lineTo(-2, 13);
  ctx.lineTo(-2, 6);
  ctx.bezierCurveTo(-8, 4, -10, -4, -10, -17);
  ctx.fill();
  ctx.restore();
}

// ──── Sync test ────

export function drawSyncTest(painter: Painter, screen: GameScreen, area: Area, nowCoreSec: number, t: Translate): void {
  const { ctx, theme } = painter;
  const test = screen.syncTest;
  if (!test) return;
  ctx.fillStyle = theme.background;
  ctx.fillRect(0, 0, area.width, area.height);
  if (test.firstClickCoreSec !== null && syncFlashOn(nowCoreSec - test.firstClickCoreSec, test.latencyMs)) {
    ctx.fillStyle = theme.text;
    ctx.beginPath();
    ctx.arc(area.width / 2, area.height / 2, Math.min(area.width, area.height) * 0.22, 0, 2 * Math.PI);
    ctx.fill();
  }
  const text = textItem(painter, area, t('display.test_sync_move_latency'), 24, 600);
  text.draw(area.height - 64 - text.height);
}
