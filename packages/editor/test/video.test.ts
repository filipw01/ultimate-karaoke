import assert from 'node:assert/strict';
import { test } from 'node:test';
import { correctionFor, videoSec } from '../src/song-video.ts';

test('standing: at the very place, and not again once it is there', () => {
  assert.deepEqual(correctionFor(3, 5, 0, 0.1), { jumpTo: 5, playbackRate: 1 });
  assert.deepEqual(correctionFor(5.01, 5, 0, 0.1), { jumpTo: null, playbackRate: 1 });
});

test('going on: a little late or early is made up without a jump, more with one that counts how long it takes', () => {
  assert.deepEqual(correctionFor(5, 5.01, 0.5, 0.1), { jumpTo: null, playbackRate: 0.5 });
  const [late, early] = [correctionFor(5, 5.05, 1, 0.1), correctionFor(5.05, 5, 1, 0.1)];
  assert.ok(late.jumpTo === null && late.playbackRate > 1 && late.playbackRate <= 1.25);
  assert.ok(early.jumpTo === null && early.playbackRate < 1 && early.playbackRate >= 0.75);
  assert.deepEqual(correctionFor(5, 7, 1, 0.1), { jumpTo: 7.1, playbackRate: 1 });
  assert.deepEqual(correctionFor(5, 7, 4, 0.1), { jumpTo: 7.4, playbackRate: 4 });
});

test('VIDEOGAP: that much further in the video; below zero it counts as none, as on the TV', () => {
  assert.deepEqual([videoSec(10, 2.5), videoSec(10, 0), videoSec(10, -3)], [12.5, 10, 10]);
});
