import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { MICROPHONE, MUSIC, fractionOf, fractionOfDb } from '../src/meter.ts';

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

});
