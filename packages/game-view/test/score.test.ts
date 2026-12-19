import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { FLARES, burst, flareAt, flareShare, goldenSparkles, moveMeter, noteStars, ratingAt, scatter, shimmer, starShower, twinkle } from '../src/effects.ts';
import type { ScoreMessage } from '../src/index.ts';
import {
  countedScore, isDip, percentText, revealOrder, scoreSettledSec, scoreShare, showerSinceSec, trendAlpha, trendHeights, trendOf, trophyAlpha, winnerOf,
} from '../src/score.ts';

const scoreOf = (...players: [score: number, place: number][]): ScoreMessage => ({
  type: 'score', atCoreSec: 0, stoppedAtSec: null, skippedNotes: false, speed: 1, countsAsPlay: true,
  rows: players.map(([score, place], i) => ({ playerId: i + 1, name: `${i + 1}`, micName: 'Mic', color: 'blue', mark: 'plain', score, possibleScore: 10_000, place, difficulty: 'Easy', trend: null })),
});

describe('the score screen', () => {
  // As in podium_tests.
  test('bronze first, gold last, and only places somebody has', () => {
    assert.deepEqual(revealOrder([1, 2, 3, 0]), [3, 2, 1]);
    assert.deepEqual(revealOrder([1, 1, 3]), [3, 1]);
    assert.deepEqual(revealOrder([0, 0]), []);
  });
  test('the score counts up in 1.8 seconds, fast at first', () => {
    const [row] = scoreOf([8000, 1]).rows;
    assert.deepEqual([-1, 0, 0.9, 1.8, 9].map(s => countedScore(row!, s)), [0, 0, 7000, 8000, 8000]);
  });
  test('the bar is the share of what was possible', () => {
    const row = { ...scoreOf([3000, 1]).rows[0]!, possibleScore: 4000 };
    assert.equal(scoreShare(row, 3000), 0.75);
    assert.equal(scoreShare({ ...row, possibleScore: 0 }, 0), 0);
    assert.deepEqual([0.75, 0.125, 1].map(percentText), ['75 %', '12 %', '100 %']);
  });
  test('trophies come after the count, 0.7 seconds apart', () => {
    const score = scoreOf([9100, 1], [7000, 2], [5000, 3], [1200, 0]);
    const at = (sec: number) => score.rows.map(row => Number(trophyAlpha(score, row, sec).toFixed(2)));
    assert.deepEqual(at(1.79), [0, 0, 0, 0]);
    assert.deepEqual(at(2), [0, 0, 0.5, 0]);
    assert.deepEqual(at(2.7), [0, 0.5, 1, 0]);
    assert.deepEqual(at(9), [1, 1, 1, 0]);
    assert.equal(showerSinceSec(score, 4).toFixed(1), '0.8', 'the stars start with gold');
    assert.equal(scoreSettledSec(score).toFixed(1), '8.2');
  });
  test('two winners share gold, and it comes second', () => {
    const score = scoreOf([8000, 1], [6000, 3], [8000, 1]);
    assert.deepEqual(score.rows.map(row => trophyAlpha(score, row, 2.3)), [0, 1, 0]);
    assert.deepEqual(score.rows.map(row => trophyAlpha(score, row, 3)), [1, 1, 1]);
    assert.equal(winnerOf(score)?.playerId, 1);
  });
  test('the graphs come with the last trophy, or right after the count', () => {
    const at = (score: ScoreMessage) => [1.79, 2, 2.2, 2.7, 3.1].map(sec => Number(trendAlpha(score, sec).toFixed(2)));
    assert.deepEqual(at(scoreOf([9100, 1], [7000, 2])), [0, 0, 0, 0.5, 1]);
    assert.deepEqual(at(scoreOf([9100, 1])), [0, 0.5, 1, 1, 1]);
    assert.deepEqual(at(scoreOf([0, 0])), [0, 0.5, 1, 1, 1]);
    assert.ok(scoreSettledSec(scoreOf([0, 0])) > 2.2);
  });
  test('what stands under the bar', () => {
    const under = (shares: number[], endsWithThisSong: boolean, countsAsPlay = true) => {
      const score = { ...scoreOf([100, 1]), countsAsPlay };
      const { graph, text } = trendOf(score, { ...score.rows[0]!, trend: { shares, endsWithThisSong } });
      return [graph?.shares.length ?? 0, text];
    };
    assert.deepEqual(under([0.5, 0.6], true), [2, 'display.trend_title']);
    assert.deepEqual(under([0.5], true), [0, 'display.trend_first'], 'one point is no graph');
    assert.deepEqual(under([0.5], false, false), [1, 'display.trend_not_counted'], 'the earlier ones show');
    assert.deepEqual(under([], false, false), [0, 'display.trend_not_counted']);
    assert.deepEqual(under([0.5], false), [1, 'display.trend_title'], 'this player did not sing today');
    assert.deepEqual(under([], false), [0, null], 'nor ever before');
    const [row] = scoreOf([100, 1]).rows;
    assert.deepEqual(trendOf(scoreOf([100, 1]), row!), { graph: null, text: null });
  });
  test('the graph is as high as the singer\'s own range, but a few per cent stay small', () => {
    const heights = (...shares: number[]) => trendHeights(shares).map(h => Number(h.toFixed(2)));
    assert.deepEqual(heights(0.2, 1, 0.6), [0, 1, 0.5]);
    assert.deepEqual(heights(0.5, 0.56), [0.4, 0.6]);
    assert.deepEqual(heights(0.5), [0.5]);
  });
  test('dips have their percentage below', () => {
    const dips = (...shares: number[]) => shares.map((_, i) => isDip(shares, i));
    assert.deepEqual(dips(0.5, 0.8, 0.3, 0.3, 0.9, 0.1), [true, false, false, false, false, true]);
    assert.deepEqual(dips(0.5), [false]);
  });
  test('no winner without points', () => assert.equal(winnerOf(scoreOf([0, 0])), null));
});

describe('effects', () => {
  const stars = (draw: (put: (...star: number[]) => void) => void) => {
    const all: number[][] = [];
    draw((...star) => all.push(star));
    return all;
  };
  const bar = { x: 100, y: 50, width: 60, height: 40 };

  test('a hit flares up, peaks at 40 % and settles', () => {
    const flare = (sec: number) => flareAt(FLARES.normal, flareShare(sec));
    assert.deepEqual(flare(-1), FLARES.normal.start);
    assert.deepEqual(flare(0.2), FLARES.normal.peak);
    assert.deepEqual(flare(Infinity), FLARES.normal.settled);
    assert.ok(flare(0.1).border > 0.6 && flare(0.1).border < 1);
  });
  test('the word pops up, rises and fades', () => {
    assert.equal(ratingAt(-0.01), null);
    assert.deepEqual(ratingAt(0), { scale: 0, rise: 0, alpha: 1 });
    assert.deepEqual(ratingAt(0.35), { scale: 1, rise: 0, alpha: 1 });
    assert.equal(ratingAt(0.9)!.alpha.toFixed(2), '0.70');
    assert.equal(ratingAt(1)!.alpha.toFixed(2), '0.35');
    assert.equal(ratingAt(1.11), null);
    assert.equal(ratingAt(NaN), null);
  });
  test('scattered numbers are the same every time and spread out', () => {
    const all = Array.from({ length: 1000 }, (_, i) => scatter(i - 200));
    assert.ok(all.every(v => v >= 0 && v <= 1));
    assert.ok(Math.abs(all.reduce((a, b) => a + b) / 1000 - 0.5) < 0.05);
    assert.equal(scatter(17), scatter(17));
    // Computed with the C# arithmetic: 32 bits, without a sign.
    const csharp = (i: number) => {
      let h = (BigInt(i >>> 0) * 2654435761n) & 0xffffffffn;
      h ^= h >> 15n;
      h = (h * 2246822519n) & 0xffffffffn;
      h ^= h >> 13n;
      return Number(h & 0xffffn) / 65535;
    };
    for (const i of [1, 2, 77, 4242, -5]) assert.equal(scatter(i), csharp(i));
  });
  test('stars twinkle between nothing and all', () => {
    assert.equal(twinkle(0, 0), 0);
    assert.equal(twinkle(0, 0.5), 1);
    for (let sec = 0; sec < 3; sec += 0.1) assert.ok(shimmer(sec) >= 0.75 && shimmer(sec) <= 1);
  });
  test('a perfect note has three stars at its corner, left of a badge', () => {
    assert.deepEqual(stars(put => noteStars(bar, 0, 0, false, put)).map(s => s.slice(0, 2)), [[156, 48], [145, 53], [162, 57]]);
    assert.equal(stars(put => noteStars(bar, 0, 0, true, put))[0]![0], 136);
  });
  test('a golden note has a star every 12 pixels of what was sung', () => {
    const all = stars(put => goldenSparkles(bar, 100, 148, 1, 3, put));
    assert.equal(all.length, 5);
    assert.ok(all.every(([x, y]) => x! >= 100 && x! <= 148 && y! >= 50 && y! <= 90));
  });
  test('a full phrase bursts for 0.7 seconds', () => {
    const lane = { x: 0, y: 0, width: 1000, height: 300 };
    assert.ok(stars(put => burst(lane, 0.2, put)).length > 30);
    for (const sec of [-0.1, 0.7, NaN]) assert.equal(stars(put => burst(lane, sec, put)).length, 0);
  });
  test('the winner\'s stars stay on the screen and fade in and out', () => {
    const peak = (sec: number) => Math.max(0, ...stars(put => starShower(800, 600, sec, put)).map(s => s[3]!));
    assert.ok(peak(0.05) < 0.1 && peak(2.5) > 0.8 && peak(4.95) < 0.06);
    assert.equal(peak(5), 0);
    for (let sec = 0; sec < 5; sec += 0.5) assert.ok(stars(put => starShower(800, 600, sec, put)).every(s => s[1]! >= 0 && s[1]! < 600));
  });
  test('the meter jumps up and falls slowly', () => {
    const bars = [0, 0, 0, 0, 0];
    moveMeter(bars, 1, 0, 0.016);
    assert.ok(bars.every(b => b >= 0.55 && b <= 1));
    const before = [...bars];
    moveMeter(bars, 0, 0.1, 0.1);
    assert.deepEqual(bars.map((b, i) => (before[i]! - b).toFixed(2)), Array(5).fill('0.25'));
    moveMeter(bars, 0, 99, 5);
    assert.ok(bars.some(b => b > 0), 'a pause between two frames counts as 0.1 seconds at most');
  });
});
