import { roundHalfEven } from './lane.ts';
import type { ScoreGraph, ScoreRow } from './messages.ts';

const COUNT_UP_SEC = 1.8;
const FADE_SEC = 0.4;

const clamp01 = (value: number): number => Math.min(1, Math.max(0, value));

/** The counted-up score at a moment. */
export function countedScore(row: ScoreRow, sinceSec: number): number {
  const share = clamp01(sinceSec / COUNT_UP_SEC);
  return roundHalfEven(row.score * (1 - (1 - share) ** 3));
}

/** The counted-up score as a share of what was possible. */
export const scoreShare = (row: ScoreRow, counted: number): number => (row.possibleScore > 0 ? Math.min(1, counted / row.possibleScore) : 0);
export const percentText = (share: number): string => `${roundHalfEven(share * 100)} %`;

/** The crown and the names at the graph's lines appear once the points finish counting: before, they would tell who won. */
export const settledAlpha = (sinceSec: number): number => clamp01((sinceSec - COUNT_UP_SEC) / FADE_SEC);
/** The graph is drawn from its start to its end meanwhile. */
export const graphShare = (sinceSec: number): number => clamp01(sinceSec / COUNT_UP_SEC);
export const SCORE_SETTLED_SEC = COUNT_UP_SEC + FADE_SEC + 0.1;

// ──── The graph of the song just sung ────

/** The labels of an axis from 0: round steps, at most `most` of them. */
export function ticks(to: number, steps: readonly number[], most: number): number[] {
  const step = steps.find(s => to / s <= most) ?? steps.at(-1)! * Math.ceil(to / steps.at(-1)! / most);
  return Array.from({ length: Math.floor(to / step + 1e-9) + 1 }, (_, i) => i * step);
}
export const TIME_STEPS = [5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600];
const POINT_STEPS = [50, 100, 250, 500];

/**
 * The points' axis: its labels from 0, the last one at or above every line, with at most `most` steps. Points have no upper
 * limit (a whole song gives about 120 000), so the steps have none either: 1000, 2000, 2500, 5000, 10 000 and so on.
 */
export function pointTicks(rows: readonly ScoreRow[], most: number): number[] {
  const highest = Math.max(POINT_STEPS[0]!, ...rows.flatMap(row => row.points));
  const fits = (step: number) => highest / step <= Math.max(1, most);
  let step = POINT_STEPS.find(fits);
  for (let ten = 1000; !step; ten *= 10) step = [ten, 2 * ten, 2.5 * ten, 5 * ten].find(fits);
  const chosen = step!;
  return Array.from({ length: Math.ceil(highest / chosen) + 1 }, (_, i) => i * chosen);
}

/** Pieces of the times' list, first and last index, that were sung or jumped over in one go. They share their ends. */
export function pieces({ atSec, skipped }: ScoreGraph): { from: number; to: number; skipped: boolean }[] {
  const found: { from: number; to: number; skipped: boolean }[] = [];
  for (let i = 1; i < atSec.length; i++) {
    const middle = (atSec[i - 1]! + atSec[i]!) / 2;
    const isSkipped = skipped.some(([from, to]) => middle > from && middle < to);
    const last = found.at(-1);
    if (last?.skipped === isSkipped) last.to = i;
    else found.push({ from: i - 1, to: i, skipped: isSkipped });
  }
  return found;
}

/** Each one's points less the middle of all, at every time: who is ahead of the others, and who behind. */
export function aheadOfMiddle(points: readonly (readonly number[])[], times: number): number[][] {
  const middles = Array.from({ length: times }, (_, at) => points.reduce((sum, own) => sum + (own[at] ?? 0), 0) / Math.max(1, points.length));
  return points.map(own => middles.map((middle, at) => (own[at] ?? 0) - middle));
}

const FAR_STEPS = [1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10];

/** How far up and down such a graph goes: the round number that holds all. */
export function farthest(ahead: readonly (readonly number[])[]): number {
  const most = Math.max(100, ...ahead.map(own => own.reduce((far, points) => Math.max(far, Math.abs(points)), 0)));
  const power = 10 ** Math.floor(Math.log10(most));
  return Math.round(FAR_STEPS.find(step => step * power >= most)! * power);
}

/**
 * Lines that lie on each other, side by side: for each line its heights, at least `most` pixels from the others' at every
 * time, moved as little as that allows, evenly to both sides. All begin as one: until somebody has points they are at 0,
 * which is at `bottom`. Lines that only touch keep their order, so they do not jump about.
 */
export function sideBySide(lines: readonly (readonly number[])[], most: number, bottom: number): number[][] {
  const placed: number[][] = lines.map(() => []);
  const endOf = (line: number) => lines[line]!.at(-1) ?? 0;
  const order = lines.map((_, i) => i).sort((a, b) => endOf(a) - endOf(b) || a - b);
  for (let at = 0; at < (lines[0]?.length ?? 0); at++) {
    const y = (line: number) => lines[line]![at]!;
    const apart = Math.min(most, bottom - Math.min(...lines.map(heights => heights[at]!)));
    // One that is clearly past its neighbour changes places with it
    for (let i = 1; i < order.length; i++)
      for (let k = i; k > 0 && y(order[k - 1]!) - y(order[k]!) >= most; k--) [order[k - 1], order[k]] = [order[k]!, order[k - 1]!];
    // Those too near each other move away from their common middle
    const groups: { sum: number; count: number }[] = [];
    order.forEach((line, i) => {
      let group = { sum: y(line) - i * apart, count: 1 };
      for (let last = groups.at(-1); last && last.sum / last.count >= group.sum / group.count; last = groups.at(-1)) {
        group = { sum: group.sum + last.sum, count: group.count + last.count };
        groups.pop();
      }
      groups.push(group);
    });
    const tops = groups.flatMap(({ sum, count }) => Array<number>(count).fill(sum / count));
    order.forEach((line, i) => placed[line]!.push(tops[i]! + i * apart));
  }
  return placed;
}

/** Middles of labels, at least `apart` from each other and inside, as near as that allows to where they belong. */
export function spread(wanted: readonly number[], apart: number, from: number, to: number): number[] {
  const order = wanted.map((_, i) => i).sort((a, b) => wanted[a]! - wanted[b]! || a - b);
  const placed = [...wanted];
  let least = from;
  for (const i of order) least = (placed[i] = Math.max(placed[i]!, least)) + apart;
  let most = to;
  for (const i of order.reverse()) most = (placed[i] = Math.min(placed[i]!, most)) - apart;
  return placed;
}
