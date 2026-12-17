import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { PlaybackMessage } from '../src/audio.ts';
import { STOPPED, ask, giveUp, heard, isMoving, momentAt, settled } from '../src/clock.ts';

const message = (more: Partial<PlaybackMessage> = {}): PlaybackMessage =>
  ({ playing: true, atMs: 1000, positionMs: 5000, speed: 1, loop: null, jump: 1, jumpAtMs: 1000, ...more });
const at = (clock: typeof STOPPED, ms: number) => momentAt(clock, ms).playheadMs;

test('between two messages the playhead goes on at the song\'s speed', () => {
  const clock = heard(STOPPED, message());
  assert.deepEqual(momentAt(clock, 1100), { playing: true, playheadMs: 5100 });
  assert.equal(at(heard(STOPPED, message({ speed: 0.5 })), 1100), 5050);
  assert.equal(at(heard(STOPPED, message({ playing: false })), 1100), 5000);
});

test('a jump counts from the moment it is heard', () => {
  const clock = heard(heard(STOPPED, message()), message({ atMs: 1200, positionMs: 9000, jump: 2, jumpAtMs: 1200 }));
  assert.deepEqual([at(clock, 1199), at(clock, 1200)], [5199, 9000]);
});

test('in a loop it goes round; from behind it doesn\'t jump in', () => {
  const loop = { startMs: 5000, endMs: 6000 };
  assert.equal(at(heard(STOPPED, message({ positionMs: 5900, loop })), 1200), 5100);
  assert.equal(at(heard(STOPPED, message({ positionMs: 6500, loop })), 1200), 6700);
  // The message is ahead and already in the next round
  assert.equal(at(heard(STOPPED, message({ atMs: 1100, positionMs: 5050, loop })), 1000), 5950);
});

test('what was asked shows at once and holds until the answer is heard', () => {
  let clock = heard(STOPPED, message());
  clock = ask(clock, 1100, { playing: true, positionMs: 20_000 });
  assert.equal(at(clock, 1110), 20_000);
  clock = heard(clock, message({ atMs: 1170, positionMs: 5170 })); // sent before the seek
  assert.equal(at(clock, 1150), 20_000);
  clock = heard(clock, message({ atMs: 1180, positionMs: 20_000, jump: 2, jumpAtMs: 1180 }));
  assert.deepEqual([at(clock, 1170), at(clock, 1190)], [20_000, 20_010]);
  assert.deepEqual([settled(clock, 1170).asked === null, settled(clock, 1190).asked === null], [false, true]);
});

test('an answer that doesn\'t come, and one that is refused', () => {
  const clock = ask(heard(STOPPED, message({ playing: false })), 1000, { playing: true });
  assert.equal(momentAt(clock, 1900).playing, true);
  assert.equal(momentAt(clock, 2100).playing, false);
  assert.equal(momentAt(giveUp(clock), 1100).playing, false);
});

test('while the playhead is dragged it stays where the pointer is', () => {
  const clock = ask(heard(STOPPED, message()), 1000, { playing: true, positionMs: 7000, held: true });
  assert.equal(at(clock, 60_000), 7000);
});

test('whether the next frame looks different', () => {
  assert.equal(isMoving(STOPPED, 0), false);
  assert.equal(isMoving(heard(STOPPED, message()), 1000), true);
  const paused = heard(STOPPED, message({ playing: false, jumpAtMs: 1500 }));
  assert.deepEqual([isMoving(paused, 1400), isMoving(paused, 1600)], [true, false]);
});
