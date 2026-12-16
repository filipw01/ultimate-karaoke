/** The score screen over time: the bars count up, then the trophies come one place after another, then the stars. */
import { roundHalfEven } from './lane.ts';
import type { ScoreMessage, ScoreRow } from './messages.ts';
import { SHOWER_SEC } from './effects.ts';

const COUNT_UP_SEC = 1.8;
const REVEAL_GAP_SEC = 0.7;
const TROPHY_FADE_SEC = 0.4;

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
  row.place > 0 ? Math.min(1, Math.max(0, (sinceSec - revealSec(score, row.place)) / TROPHY_FADE_SEC)) : 0;

/** `null` when nobody scored. */
export const winnerOf = (score: ScoreMessage): ScoreRow | null => score.rows.find(r => r.place === 1) ?? null;

/** The winner's stars start with the gold trophy. */
export const showerSinceSec = (score: ScoreMessage, sinceSec: number): number => sinceSec - revealSec(score, 1);

/** From here on the score screen stands still. */
export const scoreSettledSec = (score: ScoreMessage): number =>
  winnerOf(score) ? revealSec(score, 1) + SHOWER_SEC : COUNT_UP_SEC;
