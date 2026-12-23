import { fit, pointsText } from './draw-lane.ts';
import { fillIn } from './draw-stages.ts';
import type { Area, Translate } from './draw-stages.ts';
import type { Rect } from './layout.ts';
import { drawBadge } from './marks.ts';
import type { ScoreMessage, ScoreRow } from './messages.ts';
import { drawText, widthOf } from './painter.ts';
import type { Painter, Weight } from './painter.ts';
import {
  TIME_STEPS, countedScore, graphShare, percentText, pieces, pointTicks, scoreShare, settledAlpha, sideBySide, spread, ticks,
} from './score.ts';
import type { GameScreen } from './screen.ts';
import { clockText, isSlowedOrFast, speedText } from './timing.ts';

const WHITE = '#ffffff';
const MUTED = '#cdc9e1';
const GAP = 24;
const join = (...parts: (string | undefined)[]) => parts.filter(Boolean).join(' · ');

function label(p: Painter, value: string, x: number, y: number, size: number, room: number,
  ink = WHITE, weight: Weight = 700, align: 'left' | 'right' = 'left') {
  drawText(p, fit(p, value, size, weight, room), x, y, size, weight, ink, align);
}

function panel({ ctx }: Painter, box: Rect, fill: string, radius = 36) {
  ctx.fillStyle = fill;
  ctx.beginPath();
  ctx.roundRect(box.x, box.y, box.width, box.height, radius);
  ctx.fill();
}

function crown({ ctx, theme }: Painter, x: number, y: number, size: number) {
  ctx.fillStyle = theme.golden;
  ctx.beginPath();
  ctx.moveTo(x, y + size * 0.12);
  for (const [dx, dy] of [[0.28, 0.37], [0.5, 0], [0.72, 0.37], [1, 0.12], [0.88, 0.72], [0.12, 0.72]] as const)
    ctx.lineTo(x + dx * size, y + dy * size);
  ctx.fill();
  ctx.fillRect(x + 0.12 * size, y + 0.8 * size, size * 0.76, size * 0.1);
}

/** The name with its badge, and a crown for the best. */
function nameLine(p: Painter, row: ScoreRow, x: number, y: number, size: number, room: number, alpha: number) {
  drawBadge(p, x + size / 2, y + size * 0.62, size * 0.95, row.color, row.mark, 0);
  const left = x + size * 1.35;
  const name = fit(p, row.name, size, 800, room - size * 2.6);
  drawText(p, name, left, y, size, 800, WHITE);
  if (row.place !== 1 || alpha <= 0) return;
  p.ctx.globalAlpha = alpha;
  crown(p, left + widthOf(p, name, size, 800) + size * 0.4, y + size * 0.18, size * 0.85);
  p.ctx.globalAlpha = 1;
}

function statsOf(row: ScoreRow, t: Translate): [string, string][] {
  const line = row.bestLine == null ? '—' : join(fillIn(t('result.line'), row.bestLine),
    row.bestLineRating == null ? '' : t('result.line' + row.bestLineRating));
  return [
    [t('result.hit'), row.notesHitPercent == null ? '—' : row.notesHitPercent + ' %'],
    ...(row.goldenTotal && row.goldenHit != null
      ? [[t('result.gold'), fillIn(t('result.of'), row.goldenHit).replace('{1}', String(row.goldenTotal))] as [string, string]] : []),
    [t('result.best'), line],
  ];
}

/** Below each other, a line above each. */
function statRows(p: Painter, stats: [string, string][], x: number, y: number, room: number, step: number, size: number) {
  stats.forEach(([key, value], i) => {
    const top = y + step * i;
    p.ctx.fillStyle = '#ffffff22';
    p.ctx.fillRect(x, top, room, 1.5);
    const at = top + (step - size * 1.21) / 2;
    label(p, key, x, at, size, room * 0.42, MUTED, 600);
    drawText(p, value, x + room, at, size, 700, WHITE, 'right', room * 0.56);
  });
}

/** One singer has a wide card, two or three have theirs beside each other, four have two rows of flat ones. */
function card(p: Painter, score: ScoreMessage, row: ScoreRow, box: Rect, since: number, t: Translate) {
  const { ctx } = p;
  const count = score.rows.length;
  const { color } = p.players[row.color];
  const pad = 28;
  const left = box.x + pad, right = box.x + box.width - pad, room = right - left;
  const alpha = settledAlpha(since);
  const counted = countedScore(row, since);
  const points = pointsText(counted);
  const share = percentText(scoreShare(row, counted));
  const rank = row.rating == null ? '' : t('result.rank' + row.rating);
  const voice = row.voice === 0 || row.voice === 1 ? row.voiceName?.trim() || fillIn(t('book.voice'), row.voice + 1) : '';
  const sangOn = join(t('difficulty.' + row.difficulty), voice);
  const stats = statsOf(row, t);

  panel(p, box, '#17142bd9', 28);
  panel(p, box, '#ffffff10', 28);
  ctx.save();
  ctx.clip();
  ctx.fillStyle = color;
  ctx.fillRect(box.x, box.y, box.width, 9);
  ctx.restore();
  const top = box.y + 24;
  if (count === 1) {
    const half = room * 0.47;
    nameLine(p, row, left, top + 4, 42, half, alpha);
    label(p, sangOn, left, top + 62, 24, half, MUTED, 600);
    drawText(p, points, left, top + 92, 104, 800, color, 'left', half);
    const x = left + room * 0.53;
    label(p, rank, x, top + 8, 36, right - x - 110);
    label(p, share, right, top + 10, 34, 105, MUTED, 700, 'right');
    statRows(p, stats, x, top + 70, right - x, 48, 27);
  } else if (count < 4) {
    nameLine(p, row, left, top, 34, room, alpha);
    label(p, sangOn, left, top + 46, 21, room, MUTED, 600);
    drawText(p, points, left, top + 72, 76, 800, color, 'left', room * 0.52);
    label(p, rank, right, top + 88, 26, room * 0.45, WHITE, 700, 'right');
    label(p, share, right, top + 122, 24, room * 0.45, MUTED, 600, 'right');
    statRows(p, stats, left, top + 170, room, 35, 22);
  } else {
    drawText(p, points, right, top - 8, 62, 800, color, 'right', room * 0.38);
    nameLine(p, row, left, top - 2, 34, room * 0.6, alpha);
    label(p, join(rank, share, sangOn), left, top + 43, 21, room - widthOf(p, pointsText(row.score), 62, 800) - 20, MUTED, 600);
    ctx.fillStyle = '#ffffff22';
    ctx.fillRect(left, top + 80, room, 1.5);
    // The best line has the longest text
    const widths = stats.length > 2 ? [0.25, 0.25, 0.5] : [0.4, 0.6];
    let x = left;
    stats.forEach(([key, value], i) => {
      const width = room * widths[i]!;
      label(p, key, x, top + 87, 18, width - 14, MUTED, 600);
      label(p, value, x, top + 109, 23, width - 14);
      x += width;
    });
  }
}

const GRID = '#ffffff1f';
const LINE = 7;
/** Between the middles of two lines that would lie on each other: both are seen. */
const APART = 11;
/** The points' labels: their size, how far one is from the next in text sizes, and how many steps look calm at most. */
const POINTS_SIZE = 21;
const POINTS_APART = 1.6;
const MOST_STEPS = 5;
const NAMES_APART = 1.45;

/** One singer's line: in the microphone's colour, with its mark as on the bars: white stripes or dots, or a hole. */
function strokeLine(p: Painter, row: ScoreRow, path: () => void, isSkipped: boolean) {
  const { ctx, players } = p;
  const { color, light } = players[row.color];
  const stroke = (style: string, width: number, dash: number[] = []) => {
    ctx.strokeStyle = style;
    ctx.lineWidth = width;
    ctx.setLineDash(dash);
    path();
    ctx.stroke();
  };
  if (isSkipped) {
    ctx.lineCap = 'butt';
    ctx.globalAlpha = 0.6;
    stroke(color, 4, [10, 10]);
    ctx.globalAlpha = 1;
    return ctx.setLineDash([]);
  }
  const mark = light ? '#000000b0' : WHITE;
  const width = row.mark === 'plain' ? LINE : LINE + 4;
  ctx.lineCap = ctx.lineJoin = 'round';
  // Dark around it: lines that cross stay apart
  stroke('#0b0918', width + 5);
  stroke(color, width);
  if (row.mark === 'striped') {
    ctx.lineCap = 'butt';
    stroke(mark, width, [7, 17]);
  } else if (row.mark === 'dotted') stroke(mark, width - 4, [0, 19]);
  else if (row.mark === 'ring') stroke('#0b0918', width - 6);
  ctx.setLineDash([]);
}

/** The points over the time of the song just sung: a line for each singer, with their name at its end. */
function drawGraph(p: Painter, { rows, graph }: ScoreMessage, box: Rect, since: number, t: Translate) {
  const { ctx } = p;
  panel(p, box, '#17142bd9', 28);
  label(p, t('result.graph'), box.x + 28, box.y + 16, 24, box.width - 56, MUTED);
  const height = box.height - 66 - 52;
  const heights = pointTicks(rows, Math.min(MOST_STEPS, Math.floor(height / (POINTS_SIZE * POINTS_APART))));
  // More for a label from a million on
  const left = Math.max(118, 14 + widthOf(p, pointsText(heights.at(-1)!), POINTS_SIZE, 600) + 20);
  const plot = { x: box.x + left, y: box.y + 66, width: box.width - left - 300, height };
  const [bottom, end] = [plot.y + plot.height, plot.x + plot.width];
  const length = Math.max(0.001, graph.endSec - graph.startSec);
  const xAt = (sec: number) => plot.x + (plot.width * (sec - graph.startSec)) / length;
  const yAt = (points: number) => bottom - (plot.height * points) / heights.at(-1)!;

  for (const [from, to] of graph.skipped) {
    const [x, width] = [xAt(from), xAt(to) - xAt(from)];
    ctx.fillStyle = '#ffffff12';
    ctx.fillRect(x, plot.y, width, plot.height);
    const text = t('result.skipped');
    if (widthOf(p, text, 19, 600) < width - 8) drawText(p, text, x + width / 2, plot.y + 6, 19, 600, MUTED, 'center');
  }
  for (const points of heights) {
    ctx.fillStyle = GRID;
    ctx.fillRect(plot.x, yAt(points) - 0.75, plot.width, 1.5);
    drawText(p, pointsText(points), plot.x - 14, yAt(points) - 13, POINTS_SIZE, 600, MUTED, 'right');
  }
  for (const sec of ticks(length, TIME_STEPS, 8)) {
    const x = xAt(graph.startSec + sec);
    ctx.fillStyle = GRID;
    ctx.fillRect(x - 0.75, bottom, 1.5, 9);
    drawText(p, clockText(sec), x, bottom + 23, 21, 600, MUTED, 'center');
  }

  const drawn = sideBySide(rows.map(row => graph.atSec.map((_, i) => yAt(row.points[i] ?? 0))), APART, bottom);

  ctx.save();
  ctx.beginPath();
  ctx.rect(plot.x - 10, plot.y - 24, 10 + plot.width * graphShare(since) + (graphShare(since) < 1 ? 0 : 10), plot.height + 48);
  ctx.clip();
  // The best on top
  const upwards = rows.map((row, i) => ({ row, heights: drawn[i]! })).sort((a, b) => a.row.score - b.row.score);
  for (const piece of pieces(graph)) {
    for (const { row, heights } of upwards) {
      strokeLine(p, row, () => {
        ctx.beginPath();
        for (let i = piece.from; i <= piece.to; i++) {
          const [x, y] = [xAt(graph.atSec[i]!), heights[i]!];
          if (i === piece.from) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
      }, piece.skipped);
    }
  }
  ctx.restore();

  const alpha = settledAlpha(since);
  if (alpha <= 0) return;
  // In a low graph smaller names, with their badges, rather than one over the other
  const size = Math.min(28, plot.height / Math.max(1, rows.length - 1) / NAMES_APART);
  const apart = size * NAMES_APART;
  const ends = drawn.map(heights => heights.at(-1) ?? bottom);
  const places = spread(ends, apart, plot.y, bottom);
  ctx.globalAlpha = alpha;
  rows.forEach((row, i) => {
    const y = places[i]!;
    ctx.strokeStyle = p.players[row.color].color;
    ctx.lineWidth = 2.5;
    ctx.beginPath();
    ctx.moveTo(end + 8, ends[i]!);
    ctx.lineTo(end + 28, y);
    ctx.stroke();
    drawBadge(p, end + 46, y, size, row.color, row.mark, 0);
    label(p, row.name, end + 70, y - size * 0.62, size, box.x + box.width - 20 - end - 70, WHITE, 800);
  });
  ctx.globalAlpha = 1;
}

function ranking(p: Painter, score: ScoreMessage, box: Rect, t: Translate) {
  const rows = score.tonight ?? [];
  panel(p, box, '#09071b99');
  const x = box.x + 34, right = box.x + box.width - 34;
  label(p, t('result.tonight').toUpperCase(), x, box.y + 42, 26, right - x, MUTED, 800);
  const step = Math.min(82, (box.height - 120) / Math.max(1, rows.length));
  const size = Math.min(31, step * 0.65);
  rows.forEach((row, i) => {
    const y = box.y + 104 + i * step;
    const points = pointsText(row.score);
    const width = widthOf(p, points, size, 700);
    drawBadge(p, x + size / 2, y + size * 0.65, size, row.color, row.mark, 0);
    label(p, row.name, x + size + 16, y, size, right - x - width - size - 28);
    drawText(p, points, right, y, size, 700, MUTED, 'right');
  });
}

/** The singers' cards on top, the graph in the rest below them. */
export function resultLayout(count: number, all: Rect): { cards: Rect[]; graph: Rect } {
  const cols = count === 4 ? 2 : count;
  const rows = count === 4 ? 2 : 1;
  const width = (all.width - (cols - 1) * GAP) / cols;
  const height = count === 1 ? 246 : count === 4 ? 172 : 304;
  const cards = Array.from({ length: count }, (_, i) =>
    ({ x: all.x + (i % cols) * (width + GAP), y: all.y + Math.floor(i / cols) * (height + GAP), width, height }));
  const y = all.y + rows * (height + GAP);
  return { cards, graph: { x: all.x, y, width: all.width, height: all.y + all.height - y } };
}

export function drawScores(p: Painter, screen: GameScreen, area: Area, now: number, t: Translate) {
  const { score, song } = screen;
  if (!score) return;
  const { ctx } = p;
  const scale = Math.min(area.width / 1920, area.height / 1080);
  ctx.save();
  ctx.translate((area.width - 1920 * scale) / 2, (area.height - 1080 * scale) / 2);
  ctx.scale(scale, scale);
  const note = join(
    score.stoppedAtSec == null ? '' : fillIn(t('display.stopped_at'), clockText(score.stoppedAtSec)),
    score.rows.length && !score.countsAsPlay ? t('display.not_counted') : '',
    isSlowedOrFast(score.speed) ? fillIn(t('display.sung_at_speed'), speedText(score.speed)) : '',
    score.skippedNotes ? t('display.skipped_not_counted') : '',
  );
  label(p, join(song?.info.title, song?.info.artist).toUpperCase(), 82, note ? 32 : 55, 31, 1756, '#eeeafb', 800);
  if (note) drawText(p, note, 82, 81, 25, 600, WHITE, 'left', 1756);

  const count = score.rows.length;
  const ranked = !!score.tonight?.length;
  const all = { x: 82, y: 126, width: ranked ? 1280 : 1756, height: 804 };
  if (!count) {
    drawText(p, t('result.nobody'), all.x + all.width / 2, 482, 58, 800, WHITE, 'center', all.width - 48);
  } else {
    const { cards, graph } = resultLayout(count, all);
    const since = now - score.atCoreSec;
    score.rows.forEach((row, i) => card(p, score, row, cards[i]!, since, t));
    drawGraph(p, score, graph, since, t);
  }
  if (ranked) ranking(p, score, { x: 1388, y: 126, width: 450, height: 804 }, t);
  const next = score.next;
  const title = next === undefined ? song?.info.nextTitle : next?.title;
  if (title) {
    const room = 1756;
    const singers = next?.singers.join(', ');
    const tail = singers ? fit(p, '· ' + singers, 37, 700, room * 0.45) : '';
    const text = fit(p, join(fillIn(t('result.next'), title), next?.artist), 37, 700, room - widthOf(p, tail, 37, 700) - 12);
    drawText(p, text, 82, 965, 37, 700, WHITE);
    if (tail) drawText(p, tail, 82 + widthOf(p, text, 37, 700) + 12, 965, 37, 700, p.theme.golden);
  }
  ctx.restore();
}
