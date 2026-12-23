import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { FLARES, burst, flareAt, flareShare, goldenSparkles, moveMeter, noteStars, ratingAt, scatter, shimmer, twinkle } from '../src/effects.ts';
import type { ScoreMessage } from '../src/index.ts';
import {
  TIME_STEPS, countedScore, graphShare, percentText, pieces, pointTicks, SCORE_SETTLED_SEC, scoreShare, settledAlpha, sideBySide, spread, ticks,
} from '../src/score.ts';

const scoreOf = (...players: [score: number, place: number][]): ScoreMessage => ({
  type: 'score', atCoreSec: 0, stoppedAtSec: null, skippedNotes: false, speed: 1, countsAsPlay: true, graph: { startSec: 0, endSec: 60, atSec: [0, 60], skipped: [] },
  rows: players.map(([score, place], i) => ({ playerId: i + 1, name: `${i + 1}`, micName: 'Mic', color: 'blue', mark: 'plain', score, possibleScore: 10_000, place, difficulty: 'Easy', points: [0, score] })),
});

describe('the score screen', () => {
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
  test('the graph is drawn while the points count, the crown and names come after', () => {
    assert.deepEqual([-1, 0.9, 1.8, 5].map(graphShare), [0, 0.5, 1, 1]);
    assert.deepEqual([1.79, 2, 2.2].map(sec => Number(settledAlpha(sec).toFixed(2))), [0, 0.5, 1]);
    assert.ok(SCORE_SETTLED_SEC > 2.2);
  });
});

describe('the graph of the song just sung', () => {
  test('the points\' axis: round steps up to the highest line', () => {
    const upTo = (...points: number[]) => pointTicks([{ ...scoreOf([0, 0]).rows[0]!, points }], 5);
    assert.deepEqual(upTo(0, 8100), [0, 2000, 4000, 6000, 8000, 10_000]);
    assert.deepEqual(upTo(0, 100, 90), [0, 50, 100]);
    assert.deepEqual(upTo(0), [0, 50], 'nobody sang anything');
    assert.deepEqual(pointTicks([], 5), [0, 50]);
    assert.deepEqual(upTo(0, 26_000), [0, 10_000, 20_000, 30_000]);
    assert.deepEqual(upTo(0, 121_000), [0, 25_000, 50_000, 75_000, 100_000, 125_000]);
  });
  test('the points\' axis has no more steps than there is room for, however many points', () => {
    for (const most of [0, 1, 2, 3, 5]) for (const top of [0, 51, 999, 14_200, 121_000, 9_999_999]) {
      const labels = pointTicks([{ ...scoreOf([0, 0]).rows[0]!, points: [0, top] }], most);
      assert.ok(labels.length >= 2 && labels.length <= Math.max(1, most) + 1, `${top} in ${most}: ${labels}`);
      assert.ok(labels[0] === 0 && labels.at(-1)! >= top);
    }
  });
  test('the time\'s axis: a few round times, however long the song', () => {
    assert.deepEqual(ticks(187, TIME_STEPS, 8), [0, 30, 60, 90, 120, 150, 180]);
    assert.deepEqual(ticks(0.2, TIME_STEPS, 8), [0]);
    for (const sec of [7, 61, 240, 899, 5000, 40_000, 90_000]) assert.ok(ticks(sec, TIME_STEPS, 8).length <= 9, `${sec}`);
  });
  test('sung and skipped pieces hang together', () => {
    const graph = { startSec: 0, endSec: 60, atSec: [0, 10, 20, 40, 50, 60], skipped: [[20, 40]] as [number, number][] };
    assert.deepEqual(pieces(graph), [{ from: 0, to: 2, skipped: false }, { from: 2, to: 3, skipped: true }, { from: 3, to: 5, skipped: false }]);
    assert.deepEqual(pieces({ ...graph, atSec: [0], skipped: [] }), []);
  });
  test('lines on each other are drawn side by side, others stay where they are', () => {
    assert.deepEqual(sideBySide([[100, 100], [50, 100], [10, 10]], 10, 400), [[100, 105], [50, 95], [10, 10]]);
    assert.deepEqual(sideBySide([[400, 200], [400, 400], [400, 400]], 10, 400), [[400, 200], [400, 395], [400, 405]],
      'one line until somebody has points, then to both sides, also at 0');
    const [a, b] = sideBySide([[100, 97, 101, 98], [99, 100, 98, 97.5]], 10, 400);
    assert.ok(a!.every((y, i) => y - b![i]! === 10), 'who is ahead by a hair changes: no jumping');
    const [c, d] = sideBySide([[100, 50], [80, 90]], 10, 400);
    assert.deepEqual([c, d], [[100, 50], [80, 90]], 'overtaken for real');
    assert.deepEqual(sideBySide([], 10, 400), []);
  });
  test('names at the lines\' ends make room for each other and stay inside', () => {
    assert.deepEqual(spread([100, 300], 40, 0, 400), [100, 300]);
    assert.deepEqual(spread([100, 100, 90, 100], 40, 0, 400), [130, 170, 90, 210]);
    assert.deepEqual(spread([400, 400, 390, 400], 40, 0, 400), [320, 360, 280, 400]);
    assert.deepEqual(spread([], 40, 0, 400), []);
  });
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
