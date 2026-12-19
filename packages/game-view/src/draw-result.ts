import { fit, pointsText } from './draw-lane.ts';
import { fillIn } from './draw-stages.ts';
import type { Area, Translate } from './draw-stages.ts';
import type { Rect } from './layout.ts';
import { drawBadge } from './marks.ts';
import type { ScoreMessage, ScoreRow, ScoreTrend } from './messages.ts';
import { drawText, widthOf } from './painter.ts';
import type { Painter, Weight } from './painter.ts';
import { countedScore, isDip, percentText, scoreShare, trendAlpha, trendHeights, trendOf } from './score.ts';
import type { GameScreen } from './screen.ts';
import { clockText, isSlowedOrFast, speedText } from './timing.ts';

const WHITE = '#ffffff';
const MUTED = '#cdc9e1';
const GAP = 26;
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

function card(p: Painter, score: ScoreMessage, row: ScoreRow, box: Rect, since: number, t: Translate) {
  const { ctx } = p;
  const compact = score.rows.length > 2;
  const color = p.players[row.color].color;
  const pad = compact ? 26 : 42;
  const left = box.x + pad, right = box.x + box.width - pad, room = right - left;
  const top = box.y + (compact ? 21 : 42);
  const badge = compact ? 30 : 41;
  const alpha = trendAlpha(since);
  const count = countedScore(row, since);
  const share = percentText(scoreShare(row, count));
  const voice = row.voice === 0 || row.voice === 1 ? row.voiceName?.trim() || fillIn(t('book.voice'), row.voice + 1) : '';
  const difficulty = t('difficulty.' + row.difficulty);

  panel(p, box, '#17142bd9');
  panel(p, box, '#ffffff10');
  ctx.save();
  ctx.clip();
  ctx.fillStyle = color;
  ctx.fillRect(box.x, box.y, box.width, compact ? 9 : 13);
  ctx.restore();
  drawBadge(p, left + badge / 2, top + badge * 0.65, badge, row.color, row.mark, 0);
  label(p, row.name, left + badge + 14, top, compact ? 32 : 46, room - 2 * badge - 28, WHITE, 800);
  if (row.place === 1 && alpha > 0) {
    ctx.globalAlpha = alpha;
    crown(p, right - badge, top + badge * 0.2, badge);
    ctx.globalAlpha = 1;
  }
  label(p, join(difficulty, voice), left, top + (compact ? 42 : 62), compact ? 21 : 25, room, MUTED, 600);
  const points = pointsText(count);
  const size = compact ? 64 : 122;
  const y = top + (compact ? 66 : 98);
  drawText(p, points, left, y, size, 800, color, 'left', compact ? room * 0.51 : room);
  const rank = row.rating == null ? '' : t('result.rank' + row.rating);
  if (compact) {
    label(p, rank, right, y + 9, 25, room * 0.47, WHITE, 700, 'right');
    label(p, share, right, y + 41, 22, room * 0.47, MUTED, 600, 'right');
  } else {
    label(p, rank, left, y + 149, 32, room - 130);
    label(p, share, right, y + 149, 31, 130, MUTED, 700, 'right');
  }

  const line = row.bestLine == null ? '—' : join(fillIn(t('result.line'), row.bestLine),
    row.bestLineRating == null ? '' : t('result.line' + row.bestLineRating));
  const stats: [string, string][] = [
    [t('result.hit'), row.notesHitPercent == null ? '—' : row.notesHitPercent + ' %'],
  ];
  if (row.goldenTotal && row.goldenHit != null) {
    stats.push([t('result.gold'), fillIn(t('result.of'), row.goldenHit).replace('{1}', String(row.goldenTotal))]);
  }
  stats.push([t('result.best'), line]);
  const start = top + (compact ? 149 : 320);
  const step = compact ? 35 : 62;
  stats.forEach(([key, value], i) => {
    const y = start + step * i;
    const size = compact ? 22 : 28;
    ctx.fillStyle = '#ffffff22';
    ctx.fillRect(left, y, room, 1.5);
    const at = y + (step - size * 1.21) / 2;
    label(p, key, left, at, size, room * 0.45, MUTED, 600);
    drawText(p, value, right, at, size, 700, WHITE, 'right', room * 0.53);
  });

  const { graph, text } = trendOf(score, row);
  if (alpha <= 0 || !text && !graph) return;
  const foot = start + stats.length * step + (compact ? 5 : 20);
  ctx.globalAlpha = alpha;
  if (text && text !== 'display.trend_not_counted') label(p, t(text), left, foot, compact ? 19 : 23, room, MUTED);
  if (graph) {
    const y = foot + (score.countsAsPlay ? compact ? 26 : 36 : 0);
    drawTrend(p, graph, color, { x: left, y, width: room, height: box.y + box.height - y - (compact ? 12 : 28) });
  }
  ctx.globalAlpha = 1;
}

function drawTrend(p: Painter, { shares, endsWithThisSong }: ScoreTrend, color: string, at: Rect) {
  const { ctx } = p;
  const small = at.height < 95;
  const step = (at.width - 56) / Math.max(1, shares.length - 1);
  const size = Math.min(small ? 17 : 20, step / 3);
  const band = size * 1.2 + 8;
  // In the shorter cards all percentages share a baseline below the graph.
  const inset = small ? 7 : band;
  const span = at.height - inset - (small ? 32 : band);
  const points = trendHeights(shares).map((height, i) => ({
    x: at.x + 28 + i * step, y: at.y + inset + (1 - height) * span,
  }));
  ctx.save();
  ctx.strokeStyle = color;
  ctx.lineWidth = small ? 3 : 5;
  ctx.lineJoin = 'round';
  ctx.beginPath();
  points.forEach(({ x, y }, i) => i ? ctx.lineTo(x, y) : ctx.moveTo(x, y));
  ctx.stroke();
  points.forEach(({ x, y }, i) => {
    const last = endsWithThisSong && i === shares.length - 1;
    ctx.beginPath();
    ctx.arc(x, y, last ? 7 : 5, 0, 2 * Math.PI);
    ctx.fillStyle = color;
    ctx.fill();
    if (last) {
      ctx.lineWidth = 3;
      ctx.strokeStyle = WHITE;
      ctx.stroke();
    }
    drawText(p, percentText(shares[i]!), x, small ? at.y + at.height - 21 : isDip(shares, i) ? y + 8 : y - band, size, 600, WHITE, 'center', step - 3);
  });
  ctx.restore();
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
    score.rows.length && !score.countsAsPlay ? t('display.trend_not_counted') : '',
    isSlowedOrFast(score.speed) ? fillIn(t('display.sung_at_speed'), speedText(score.speed)) : '',
    score.skippedNotes ? t('display.skipped_not_counted') : '',
  );
  label(p, join(song?.info.title, song?.info.artist).toUpperCase(), 82, note ? 32 : 55, 31, 1756, '#eeeafb', 800);
  if (note) drawText(p, note, 82, 81, 25, 600, WHITE, 'left', 1756);

  const cols = score.rows.length <= 1 ? 1 : 2;
  const rows = score.rows.length > 2 ? 2 : 1;
  const ranked = !!score.tonight?.length;
  const width = ranked ? 1280 : 1756;
  const w = Math.min(cols === 1 ? 900 : 860, (width - (cols - 1) * GAP) / cols);
  const h = (772 - (rows - 1) * GAP) / rows;
  const left = 82 + (width - w * cols - (cols - 1) * GAP) / 2;
  if (!score.rows.length) {
    drawText(p, t('result.nobody'), 82 + width / 2, 482, 58, 800, WHITE, 'center', width - 48);
  }
  score.rows.forEach((row, i) => {
    const x = left + (i % cols) * (w + GAP), y = 134 + Math.floor(i / cols) * (h + GAP);
    card(p, score, row, { x, y, width: w, height: h }, now - score.atCoreSec, t);
  });
  if (ranked) ranking(p, score, { x: 1388, y: 134, width: 450, height: 772 }, t);
  const next = score.next;
  const title = next === undefined ? song?.info.nextTitle : next?.title;
  if (title) {
    const room = score.nextInSec == null ? 1756 : 1480;
    const singers = next?.singers.join(', ');
    const tail = singers ? fit(p, ' · ' + singers, 37, 700, room * 0.45) : '';
    const text = fit(p, join(fillIn(t('result.next'), title), next?.artist), 37, 700, room - widthOf(p, tail, 37, 700));
    drawText(p, text, 82, 965, 37, 700, WHITE);
    if (tail) drawText(p, tail, 82 + widthOf(p, text, 37, 700), 965, 37, 700, p.theme.golden);
    if (score.nextInSec != null) {
      panel(p, { x: 1598, y: 948, width: 240, height: 82 }, WHITE, 41);
      drawText(p, fillIn(t('result.seconds'), score.nextInSec), 1718, 967, 36, 800, '#100d22', 'center', 205);
    }
  }
  ctx.restore();
}
