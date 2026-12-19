import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { GATE, INPUT_GAIN, LATENCY, MIC_DELAY, MIX, PAGE_STEPS, VOLUME, canStep, dragFrom, linear, valueAfterKey, volumeDb } from '../src/slider.ts';

describe('steps', () => {
  test('one press is one step of the setting', () => {
    assert.deepEqual([INPUT_GAIN.next(6, 1), INPUT_GAIN.next(6, -1)], [6.5, 5.5]);
    assert.deepEqual([GATE.next(-42, 1), LATENCY.next(120, 1), MIC_DELAY.next(38, -1), VOLUME.next(0.55, 1)], [-41, 125, 37, 0.56]);
  });
  test('no float dust and no −0', () => {
    assert.equal(VOLUME.next(0.29, 1), 0.3);
    assert.ok(Object.is(INPUT_GAIN.next(-0.5, 1), 0));
  });
  test('MIX: per cent up to 100 %, then half a dB up to +30 dB', () => {
    assert.equal(MIX.next(0.55, 1), 0.56);
    assert.equal(MIX.next(0.99, 1), 1);
    assert.equal(MIX.text(MIX.next(1, 1)), '+1 dB');
    assert.ok(Math.abs(20 * Math.log10(MIX.next(1, 1)) - 0.5) < 1e-9);
    assert.equal(MIX.next(MIX.next(1, 1), -1), 1);
    assert.ok(Math.abs(20 * Math.log10(MIX.max) - 30) < 1e-9);
  });
});

describe('limits', () => {
  test('a step never leaves the range', () => {
    assert.deepEqual([INPUT_GAIN.next(20, 1), INPUT_GAIN.next(-40, -1), VOLUME.next(1, 5), MIX.next(0, -1), MIX.next(MIX.max, 1)], [20, -40, 1, 0, MIX.max]);
  });
  test('− and + are off at the ends', () => {
    assert.deepEqual([canStep(VOLUME, 0, -1), canStep(VOLUME, 0, 1), canStep(VOLUME, 1, 1), canStep(VOLUME, 1, -1)], [false, true, false, true]);
    assert.deepEqual([canStep(MIX, MIX.max, 1), canStep(MIX, 0, -1)], [false, false]);
  });
  test('LATENCY: 0 to 800 ms on a bent track, so the drawing’s marks sit at their values', () => {
    assert.deepEqual([0, 15, 100, 225, 800].map(ms => LATENCY.place(ms)), [0, 0.25, 0.5, 0.75, 1]);
    assert.deepEqual([LATENCY.at(0.5), LATENCY.at(0.125), LATENCY.at(1), LATENCY.at(0.875)], [100, 10, 800, 515]);
    assert.equal(LATENCY.next(120, 1), 125, 'the steps stay even');
  });
  test('a value from outside is brought in by the first step', () => assert.equal(LATENCY.next(900, -1), 800));
});

describe('keys', () => {
  test('arrows one step, Page Up and Down ten, Home and End the ends', () => {
    const after = (key: string, value = 50) => valueAfterKey(LATENCY, value, key);
    assert.deepEqual(['ArrowRight', 'ArrowUp', 'ArrowLeft', 'ArrowDown'].map(key => after(key)), [55, 55, 45, 45]);
    assert.deepEqual([after('PageUp'), after('PageDown')], [50 + 5 * PAGE_STEPS, 0]);
    assert.deepEqual([after('Home'), after('End')], [0, 800]);
    assert.equal(after('Enter'), null);
    assert.equal(after('a'), null);
  });
});

describe('the pointer', () => {
  test('the knob stays where it was taken', () => {
    const to = dragFrom(VOLUME, 0.5, 0.52);
    assert.equal(to(0.52), 0.5);
    assert.equal(to(0.62), 0.6);
    assert.deepEqual([to(-1), to(2)], [0, 1]);
  });
  test('MIX: 100 % at 60 % of the track, and it snaps there', () => {
    assert.equal(MIX.place(1), 0.6);
    assert.equal(MIX.at(0.605), 1);
  });
});

describe('how values are written', () => {
  test('units of each setting, with a real minus', () => {
    assert.deepEqual([INPUT_GAIN.text(6), INPUT_GAIN.text(-2.5), INPUT_GAIN.text(0), GATE.text(-42)], ['+6.0 dB', '−2.5 dB', '0.0 dB', '−42 dB']);
    assert.deepEqual([VOLUME.text(0.7), LATENCY.text(120), MIX.text(0.55), MIX.text(10 ** (12 / 20))], ['70 %', '120 ms', '55 %', '+12 dB']);
  });
  test('a volume in dB, as the drawing has them', () => {
    assert.deepEqual([0.7, 0.8, 0.35, 0.55, 0.4].map(volumeDb), ['−9.3 dB', '−5.8 dB', '−27.4 dB', '−15.6 dB', '−23.9 dB']);
    assert.deepEqual([volumeDb(1), volumeDb(0)], ['0.0 dB', '−∞ dB']);
  });
  test('a scale of its own', () => {
    const percent = linear({ min: 0, max: 10, reset: 5, step: 2 }, v => `${v}!`);
    assert.deepEqual([percent.next(5, 1), percent.text(3), percent.place(5), percent.at(0.5)], [8, '3!', 0.5, 6]);
  });
});
