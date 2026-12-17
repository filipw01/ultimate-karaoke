/** The screens before and after a song: start view, "get ready", countdown, scores, sync test. Sizes as for a 1080p screen. */
import { START_SPEED } from './core.ts';
import type { PlayerColor } from './core.ts';
import { starShower } from './effects.ts';
import { LINE_HEIGHT, drawText as drawPlain, widthOf, withStars } from './painter.ts';
import type { Context, Painter, Weight } from './painter.ts';
import type { GameScreen } from './screen.ts';
import type { ScoreTrend, SongbookCode } from './messages.ts';
import type { Rect } from './layout.ts';
import {
  countedScore, isDip, percentText, scoreShare, showerSinceSec, trendAlpha, trendHeights, trendOf, trophyAlpha, winnerOf,
} from './score.ts';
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
  ctx.fillStyle = 'rgba(0, 0, 0, 0.8)';
  ctx.beginPath();
  ctx.roundRect(x, y, width, height, 16);
  ctx.fill();
  drawQr(ctx, songbook.qr, x + 16, y + 16, QR_SIZE, area.scale);
  const top = y + 16 + QR_SIZE + 8;
  drawText(painter, area, t('display.songbook'), x + width / 2, top, 20, 600);
  if (songbook.pin) drawText(painter, area, fillIn(t('display.pin'), songbook.pin), x + width / 2, top + CODE_LINE + 8, 20, 700);
}

const PAPER = '#ffffff';
const INK = '#000000';
const PAPER_MARGIN = 24;

/** As large as the screen allows, black on white whatever the theme, the address and the PIN below it. */
export function drawFullCode(painter: Painter, { qr, url, pin }: SongbookCode, area: Area, t: Translate): void {
  const { ctx } = painter;
  ctx.fillStyle = PAPER;
  ctx.fillRect(0, 0, area.width, area.height);
  const room = area.width - 2 * PAPER_MARGIN;
  const below: { text: string; size: number; weight: Weight; alpha: number; gap: number }[] = [
    ...wrapText(url, room, part => widthOf(painter, part, 40, 600)).map((text, i) => ({ text, size: 40, weight: 600 as const, alpha: 1, gap: i ? 0 : 8 })),
    ...(pin ? [{ text: fillIn(t('display.pin'), pin), size: 40, weight: 700 as const, alpha: 1, gap: 0 }] : []),
    { text: t('display.qr_close'), size: 14, weight: 600, alpha: 0.5, gap: 8 },
  ];
  let top = area.height - PAPER_MARGIN - below.reduce((sum, { size, gap }) => sum + size * LINE_HEIGHT + gap, 0);
  const size = Math.max(0, Math.min(room, top - PAPER_MARGIN));
  drawQr(ctx, qr, (area.width - size) / 2, PAPER_MARGIN + (top - PAPER_MARGIN - size) / 2, size, area.scale);
  for (const { text, size: textSize, weight, alpha, gap } of below) {
    top += gap;
    ctx.globalAlpha = alpha;
    drawPlain(painter, text, area.width / 2, top, textSize, weight, INK, 'center', room);
    top += textSize * LINE_HEIGHT;
  }
  ctx.globalAlpha = 1;
}

// ──── Scores ────

/** The scores are laid out this wide, and get smaller together where they do not fit. */
const SCORE_WIDTH = 1200;
/** Beside the scores and below them. Above them twice that: the bar of single-screen mode is there. */
const SCORE_MARGIN = 48;
const NAME_SIZE = 40;
const DIFFICULTY_SIZE = 20;
/** Under the name: the difficulty, and words about the graph. */
const NAME_ROOM = 252;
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
  const title = screen.song?.info.title ?? '';
  const alpha = trendAlpha(score, sinceSec);
  const rows = score.rows.map(row => {
    const { graph, text } = trendOf(score, row);
    const words = text ? wrapText(t(text), NAME_ROOM, part => widthOf(painter, part, 20, 600)) : [];
    const graphHeight = graph ? (score.rows.length <= 2 ? 150 : 104) : 0;
    return { row, graph, words, below: Math.max(graphHeight, words.length * DIFFICULTY_SIZE * LINE_HEIGHT) };
  });
  const rowsHeight = rows.reduce((sum, { below }) => sum + ROW_HEIGHT + below, 0);
  const headOf = (on: Area): Item[] => [textItem(painter, on, title, 40, 700), ...(note ? [textItem(painter, on, note, 20, 600, 0.7)] : [])];
  const headHeight = (head: readonly Item[]) => head.reduce((sum, item) => sum + item.height, 8 * (head.length - 1));

  const fit = Math.min(1, (area.width - 2 * SCORE_MARGIN) / SCORE_WIDTH, (area.height - 3 * SCORE_MARGIN) / (headHeight(headOf(area)) + 24 + rowsHeight));
  // Taller by one margin: so the middle is as far down as it has to be.
  const inner: Area = { width: area.width / fit, height: (area.height + SCORE_MARGIN) / fit, scale: area.scale * fit };
  ctx.setTransform(inner.scale, 0, 0, inner.scale, 0, 0);
  const left = (inner.width - SCORE_WIDTH) / 2;
  const right = left + SCORE_WIDTH;
  const head = headOf(inner);
  stack([
    { height: headHeight(head), draw: top => void head.reduce((y, item) => (item.draw(y), y + item.height + 8), top) },
    ...rows.map(({ row, graph, words, below }) => ({
      height: ROW_HEIGHT + below,
      draw: (top: number) => {
        const middle = top + ROW_HEIGHT / 2;
        const { color } = painter.players[row.color];
        const counted = countedScore(row, sinceSec);
        const share = scoreShare(row, counted);
        const text = (value: string, x: number, size: number, weight: Weight, tint: string, align: 'left' | 'right', room: number, below = 0, alpha = 1) =>
          drawText(painter, inner, value, x, middle + below - (size * LINE_HEIGHT) / 2, size, weight, alpha, align, tint, room);
        const trophy = trophyAlpha(score, row, sinceSec);
        if (trophy > 0) drawTrophy(ctx, left + 20, middle, theme.trophies[row.place - 1] ?? theme.text, trophy);
        text(row.name, left + 56, NAME_SIZE, 600, color, 'left', NAME_ROOM, (-DIFFICULTY_SIZE * LINE_HEIGHT) / 2);
        text(t(`difficulty.${row.difficulty}`), left + 56, DIFFICULTY_SIZE, 600, theme.text, 'left', NAME_ROOM, (NAME_SIZE * LINE_HEIGHT) / 2, 0.7);
        drawShare(ctx, left + 340, middle - 18, SCORE_WIDTH - 340 - 366, 36, share, color, withAlpha(theme.text, 0.2));
        text(percentText(share), right - 200, 44, 700, color, 'right', 142);
        text(`${counted}`, right, 48, 700, theme.text, 'right', 192);
        if (alpha <= 0) return;
        const foot = top + ROW_HEIGHT - 12;
        const line = DIFFICULTY_SIZE * LINE_HEIGHT;
        words.forEach((part, i) =>
          drawText(painter, inner, part, left + 56, foot + (below - words.length * line) / 2 + i * line, DIFFICULTY_SIZE, 600, 0.7 * alpha, 'left'));
        if (graph) drawTrend(painter, inner, graph, color, { x: left + 340, y: foot, width: SCORE_WIDTH - 340, height: below }, alpha);
      },
    })),
  ], 0, inner, 24);
  ctx.setTransform(area.scale, 0, 0, area.scale, 0, 0);
}

const POINT = { radius: 7, text: 20 };
const LAST_POINT = { radius: 11, ring: 4, text: 26 };
/** Few songs stay close together instead of being stretched over the whole width. */
const MAX_STEP = 130;
const TREND_LEFT = 32;
/** The last percentage stands beside its point. */
const TREND_RIGHT = 100;

/** To be read from across a room: a thick line, every point with its percentage instead of an axis, the song just sung ringed. */
function drawTrend(painter: Painter, area: Area, { shares, endsWithThisSong }: ScoreTrend, color: string, at: Rect, alpha: number): void {
  const { ctx, theme } = painter;
  const step = shares.length < 2 ? 0 : Math.min(MAX_STEP, (at.width - TREND_LEFT - TREND_RIGHT) / (shares.length - 1));
  // For a percentage above the highest point and below the lowest.
  const band = POINT.text * LINE_HEIGHT + POINT.radius;
  const points = trendHeights(shares).map((height, i) =>
    ({ x: at.x + TREND_LEFT + i * step, y: at.y + band + (1 - height) * Math.max(1, at.height - 2 * band) }));
  ctx.save();
  ctx.globalAlpha = alpha;
  ctx.strokeStyle = color;
  ctx.lineWidth = 5;
  ctx.lineCap = ctx.lineJoin = 'round';
  ctx.beginPath();
  points.forEach(({ x, y }, i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
  ctx.stroke();
  const dot = (x: number, y: number, radius: number, fill: string) => {
    ctx.fillStyle = fill;
    ctx.beginPath();
    ctx.arc(x, y, radius, 0, 2 * Math.PI);
    ctx.fill();
  };
  const isThisSong = (i: number) => endsWithThisSong && i === shares.length - 1;
  points.forEach(({ x, y }, i) => {
    if (isThisSong(i)) dot(x, y, LAST_POINT.radius + LAST_POINT.ring, theme.text);
    dot(x, y, isThisSong(i) ? LAST_POINT.radius : POINT.radius, color);
  });
  ctx.restore();
  points.forEach(({ x, y }, i) => {
    const text = percentText(shares[i]!);
    if (isThisSong(i)) {
      drawText(painter, area, text, x + LAST_POINT.radius + LAST_POINT.ring + 6, y - (LAST_POINT.text * LINE_HEIGHT) / 2, LAST_POINT.text, 600, alpha, 'left');
    } else {
      drawText(painter, area, text, x, isDip(shares, i) ? y + POINT.radius : y - POINT.radius - POINT.text * LINE_HEIGHT, POINT.text, 600, 0.8 * alpha);
    }
  });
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
