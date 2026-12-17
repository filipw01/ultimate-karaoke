import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { Frames, MICROPHONE, MUSIC, MeterState, SEGMENTS, amplitudeOfVolume, fractionOf, fractionOfDb } from '../src/meter.ts';

const near = (value: number, expected: number) => assert.ok(Math.abs(value - expected) < 1e-9, `${value}, not ${expected}`);

describe('the scale', () => {
  test('is in decibels from end to end', () => {
    near(fractionOf(MUSIC, 1), 1);
    near(fractionOf(MUSIC, 0.1), 0.5);
    near(fractionOf(MUSIC, 0.01), 0);
    assert.equal(fractionOf(MUSIC, 0), 0);
    assert.equal(fractionOf(MUSIC, 4), 1);
    near(fractionOfDb(MICROPHONE, -35), 0.5);
  });

  test('is yellow at 80 % and red at 90 % on both', () => {
    for (const scale of [MUSIC, MICROPHONE]) {
      near(fractionOfDb(scale, scale.warnDb), 0.8);
      near(fractionOfDb(scale, scale.clipDb), 0.9);
    }
  });

  test('knows that 50 % of the volume is −18 dB', () => near(amplitudeOfVolume(0.5), 0.125));
});

describe('a meter', () => {
  test('lights its segments', () => {
    const meter = new MeterState(MUSIC);
    meter.hear(0.1, 0);
    assert.equal(meter.lit, SEGMENTS / 2);
    meter.hear(0, 50);
    assert.equal(meter.lit, 0);
  });

  test('holds the loudest moment for a second, then lets it fall in two', () => {
    const meter = new MeterState(MUSIC);
    meter.hear(1, 0);
    meter.hear(0, 50);
    for (let ms = 16; ms <= 1000; ms += 16) assert.equal(meter.pass(ms), true);
    assert.equal(meter.peak, 1);
    for (let ms = 1008; ms <= 2008; ms += 10) meter.pass(ms);
    assert.ok(Math.abs(meter.peak - 0.5) < 0.02, String(meter.peak));
    let ms = 2008;
    while (meter.pass(ms += 10)) assert.ok(ms < 4000);
    assert.equal(meter.peak, 0);
  });

  test('does not fall at once after a long frame', () => {
    const meter = new MeterState(MUSIC);
    meter.hear(1, 0);
    meter.hear(0, 10);
    meter.pass(16);
    meter.pass(60_000);
    assert.ok(meter.peak > 0.94);
  });
});

test('frames: one for all, none at rest', () => {
  const asked: ((nowMs: number) => void)[] = [];
  const frames = new Frames(frame => void asked.push(frame));
  const drawn: string[] = [];
  let left = 2;
  const a = () => (drawn.push('a'), --left > 0);
  const b = () => (drawn.push('b'), false);
  frames.start(a);
  frames.start(b);
  assert.equal(asked.length, 1);
  asked.shift()!(0);
  asked.shift()!(16);
  assert.deepEqual([drawn.join(''), asked.length], ['aba', 0]);
  left = 5;
  frames.start(a);
  frames.stop(a);
  asked.shift()!(32);
  assert.deepEqual([drawn.join(''), asked.length], ['aba', 0]);
});
