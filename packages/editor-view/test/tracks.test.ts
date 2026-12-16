import assert from 'node:assert/strict';
import { test } from 'node:test';
import { firstFrom, inOctaveOf, peakBetween } from '../src/index.ts';

test('the first frame at or after a moment', () => {
  assert.deepEqual([-1, 10, 11, 30, 31].map(ms => firstFrom([10, 20, 30], ms)), [0, 0, 1, 2, 3]);
  assert.equal(firstFrom([], 5), 0);
});

test('a pitch in the octave nearest to a note', () => {
  assert.deepEqual([72, 48, 65, 67, 53, 60.5].map(pitch => inOctaveOf(pitch, 60)), [60, 60, 65, 55, 65, 60.5]);
});

test('the loudest of several peaks, between two of them a value in between, beyond them nothing', () => {
  const peaks = { values: [0, 0.2, 1, 0.4], perSecond: 10 };
  assert.deepEqual([peakBetween(peaks, 0, 0.25), peakBetween(peaks, 0.3, 9)], [1, 0.4]);
  assert.ok(Math.abs(peakBetween(peaks, 0.14, 0.16) - 0.6) < 1e-9);
  assert.deepEqual([peakBetween(peaks, -2, -1), peakBetween(peaks, 1, 2), peakBetween({ values: [], perSecond: 10 }, 0, 1)], [0, 0, 0]);
});
