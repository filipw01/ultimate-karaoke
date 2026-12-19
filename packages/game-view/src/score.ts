import { roundHalfEven } from './lane.ts';
import type { ScoreMessage, ScoreRow, ScoreTrend } from './messages.ts';
const COUNT_UP_SEC = 1.8;
const FADE_SEC = 0.4;

/** The counted-up score at a moment. */
export function countedScore(row: ScoreRow, sinceSec: number): number {
  const share = Math.min(1, Math.max(0, sinceSec / COUNT_UP_SEC));
  return roundHalfEven(row.score * (1 - (1 - share) ** 3));
}

/** The counted-up score as a share of what was possible. */
export const scoreShare = (row: ScoreRow, counted: number): number => (row.possibleScore > 0 ? Math.min(1, counted / row.possibleScore) : 0);
export const percentText = (share: number): string => `${roundHalfEven(share * 100)} %`;

/** The crown and history appear together once the points finish counting. */
export const trendAlpha = (sinceSec: number): number => Math.min(1, Math.max(0, (sinceSec - COUNT_UP_SEC) / FADE_SEC));
export const SCORE_SETTLED_SEC = COUNT_UP_SEC + FADE_SEC + 0.1;

/** What stands under a singer's score. One point is no graph: after the first song that counts, words say when it starts. */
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
