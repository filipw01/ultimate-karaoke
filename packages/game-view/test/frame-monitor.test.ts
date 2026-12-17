import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { FrameMonitor, struggled } from '../src/index.ts';
import type { FrameCounts, PlaybackState } from '../src/index.ts';

/** A display whose frames come when the test says. */
function display() {
  const told: FrameCounts[] = [];
  const monitor = new FrameMonitor(counts => told.push(counts));
  let now = 5000;
  return {
    told,
    go: (state: PlaybackState) => monitor.receive({ type: 'stage', state, countdown: 0, speedDrop: 0, hasVideo: false }),
    frames(count: number, everyMs: number, goesOn = true) {
      for (let i = 0; i < count; i++) monitor.drawn(now += everyMs, goesOn);
    },
  };
}

describe('how evenly a display draws', () => {
  test('told once after each song, counted anew for the next', () => {
    const { told, go, frames } = display();
    go('Countdown');
    go('Playing');
    frames(1, 16);
    frames(400, 16);
    frames(20, 51);
    go('Paused');
    frames(10, 16);
    go('Playing');
    assert.deepEqual(told, [], 'not in the song');
    go('Score');
    assert.deepEqual(told, [{ frames: 430, slow: 20 }]);
    frames(50, 100);
    go('Loaded');
    go('Countdown');
    go('Playing');
    frames(5, 16);
    go('Idle');
    assert.deepEqual(told.slice(1), [{ frames: 5, slow: 0 }], 'the score screen is not in it');
  });

  test('50 ms is in time, a second and more is a pause', () => {
    const { told, go, frames } = display();
    go('Playing');
    frames(1, 16);
    frames(3, 50);
    frames(2, 1000);
    frames(1, 999);
    go('Score');
    assert.deepEqual(told, [{ frames: 4, slow: 1 }]);
  });

  test('a frame after a rest is not late', () => {
    const { told, go, frames } = display();
    go('Countdown');
    frames(3, 900, false);
    go('Playing');
    frames(1, 900);
    frames(2, 16);
    go('Score');
    assert.deepEqual(told, [{ frames: 2, slow: 0 }]);
  });

  test('nothing drawn, nothing told', () => {
    const { told, go } = display();
    go('Countdown');
    go('Loaded');
    assert.deepEqual(told, []);
  });

  test('too slow for the effects: one frame in twenty, of at least 300', () => {
    assert.equal(struggled({ frames: 300, slow: 15 }), true);
    assert.equal(struggled({ frames: 300, slow: 14 }), false);
    assert.equal(struggled({ frames: 299, slow: 299 }), false);
    assert.equal(struggled({ frames: 10_000, slow: 499 }), false);
  });
});
