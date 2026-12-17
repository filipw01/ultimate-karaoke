/** The score screen over time: the bars count up, then the trophies come one place after another, then the stars. */
import { roundHalfEven } from './lane.ts';
import type { ScoreMessage, ScoreRow, ScoreTrend } from './messages.ts';
import { SHOWER_SEC } from './effects.ts';

const COUNT_UP_SEC = 1.8;
const REVEAL_GAP_SEC = 0.7;
const FADE_SEC = 0.4;

/** Bronze first, so gold comes last. Places that nobody has are left out. */
export const revealOrder = (places: readonly number[]): number[] => [...new Set(places)].filter(p => p > 0).sort((a, b) => b - a);

/** The counted-up score at a moment. */
export function countedScore(row: ScoreRow, sinceSec: number): number {
  const share = Math.min(1, Math.max(0, sinceSec / COUNT_UP_SEC));
  return roundHalfEven(row.score * (1 - (1 - share) ** 3));
}

/** The bar's length: the counted-up score as a share of what was possible. */
export const scoreShare = (row: ScoreRow, counted: number): number => (row.possibleScore > 0 ? Math.min(1, counted / row.possibleScore) : 0);
export const percentText = (share: number): string => `${roundHalfEven(share * 100)} %`;

const revealSec = (score: ScoreMessage, place: number): number =>
  COUNT_UP_SEC + revealOrder(score.rows.map(r => r.place)).indexOf(place) * REVEAL_GAP_SEC;

export const trophyAlpha = (score: ScoreMessage, row: ScoreRow, sinceSec: number): number =>
  row.place > 0 ? Math.min(1, Math.max(0, (sinceSec - revealSec(score, row.place)) / FADE_SEC)) : 0;

/** `null` when nobody scored. */
export const winnerOf = (score: ScoreMessage): ScoreRow | null => score.rows.find(r => r.place === 1) ?? null;

/** The winner's stars start with the gold trophy. */
export const showerSinceSec = (score: ScoreMessage, sinceSec: number): number => sinceSec - revealSec(score, 1);

/** From here on the score screen stands still. */
export const scoreSettledSec = (score: ScoreMessage): number =>
  winnerOf(score) ? revealSec(score, 1) + SHOWER_SEC : COUNT_UP_SEC + FADE_SEC + 0.1;

// ──── Each singer's graph ────

/** The graphs would tell the result: they come with the last trophy. */
export function trendAlpha(score: ScoreMessage, sinceSec: number): number {
  const trophies = revealOrder(score.rows.map(r => r.place)).length;
  return Math.min(1, Math.max(0, (sinceSec - COUNT_UP_SEC - Math.max(0, trophies - 1) * REVEAL_GAP_SEC) / FADE_SEC));
}

/** What stands under a singer's bar. One point is no graph: after the first song that counts, words say when it starts. */
export function trendOf(score: ScoreMessage, { trend }: ScoreRow): { graph: ScoreTrend | null; text: string | null } {
  if (!trend) return { graph: null, text: null };
  const isFirst = trend.endsWithThisSong && trend.shares.length === 1;
  const graph = trend.shares.length === 0 || isFirst ? null : trend;
  return { graph, text: !score.countsAsPlay ? 'display.trend_not_counted' : isFirst ? 'display.trend_first' : graph ? 'display.trend_title' : null };
}

/** The height is the singer's own lowest to highest score, or small changes would look flat. But a few per cent are no drama. */
const MIN_SPAN = 0.3;

/** How high the points are, 0 to 1. */
export function trendHeights(shares: readonly number[]): number[] {
  const low = Math.min(...shares);
  const range = Math.max(...shares) - low;
  const span = Math.max(MIN_SPAN, range);
  return shares.map(share => (share - low + (span - range) / 2) / span);
}

/** In a dip the line goes up on both sides: the percentage stands below the point, not in the line. */
export const isDip = (shares: readonly number[], i: number): boolean =>
  shares.length > 1 && [shares[i - 1], shares[i + 1]].every(beside => beside === undefined || beside > shares[i]!);
