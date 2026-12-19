import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { Drag, Sending, placeOf, stepped, valueAfterKey, valueAt } from '../src/fader.ts';
const INPUT_GAIN = { min: -40, max: 20, reset: -2, step: 0.5 };
const GATE = { min: -70, max: -20, reset: -50, step: 1 };
const VOLUME = { min: 0, max: 1, reset: 0.8, step: 0.01 };
const LATENCY = { min: 0, max: 800, reset: 0, step: 5 };

const settle = () => new Promise<void>(done => setImmediate(done));

describe('a fader\'s values', () => {
  test('are steps, without rests and without −0', () => {
    assert.equal(stepped(VOLUME, 0.1 + 0.2), 0.3);
    assert.equal(stepped(INPUT_GAIN, 3.26), 3.5);
    assert.ok(Object.is(stepped(INPUT_GAIN, -0.1), 0));
    assert.equal(stepped(LATENCY, 152), 150);
    assert.equal(stepped(LATENCY, 5000), 800);
  });

  test('have a place and come back from it', () => {
    assert.equal(placeOf(INPUT_GAIN, -40), 0);
    assert.equal(placeOf(INPUT_GAIN, 20), 1);
    assert.equal(valueAt(INPUT_GAIN, placeOf(INPUT_GAIN, -2)), -2);
    assert.equal(placeOf({ min: 1, max: 1, reset: 1, step: 1 }, 1), 0);
  });

  test('follow the keys in fifty steps', () => {
    assert.equal(valueAfterKey(VOLUME, 0.5, 'ArrowRight'), 0.52);
    assert.equal(valueAfterKey(VOLUME, 0.5, 'ArrowDown'), 0.48);
    assert.equal(valueAfterKey(GATE, -50, 'ArrowUp'), -49);
    assert.equal(valueAfterKey(VOLUME, 1, 'ArrowRight'), 1);
    assert.equal(valueAfterKey(LATENCY, 200, 'Home'), 0);
    assert.equal(valueAfterKey(LATENCY, 200, 'End'), 800);
    assert.equal(valueAfterKey(LATENCY, 200, 'a'), null);
  });

  test('do not jump to where the knob was taken', () => {
    const drag = new Drag(VOLUME, 0.5, 0.52);
    assert.equal(drag.to(0.52), 0.5);
    assert.equal(drag.to(0.62), 0.6);
    assert.equal(drag.to(5), 1);
  });
});

describe('a value on its way to the core', () => {
  function sender() {
    const sent: number[] = [];
    const errors: unknown[] = [];
    const answers: { ok: () => void; fail: (error: Error) => void }[] = [];
    const later: (() => void)[] = [];
    const sending = new Sending<number>(
      value => new Promise((ok, fail) => void (sent.push(value), answers.push({ ok, fail }))), () => {}, error => errors.push(error), run => later.push(run),
    );
    return { sending, sent, errors, answers, later };
  }

  test('is shown at once; of many only the newest follows', async () => {
    const { sending, sent, answers } = sender();
    for (const value of [1, 2, 3, 4]) sending.set(value);
    assert.deepEqual([sending.shown(0), sent], [4, [1]]);
    answers[0]!.ok();
    await settle();
    assert.deepEqual(sent, [1, 4]);
  });

  test('gives way to the core\'s view once it has arrived', async () => {
    const { sending, answers } = sender();
    sending.set(5);
    sending.viewChanged();
    assert.equal(sending.shown(0), 5, 'an older view');
    answers[0]!.ok();
    await settle();
    assert.equal(sending.shown(0), 5, 'the view has not come yet');
    sending.viewChanged();
    assert.equal(sending.shown(4.9), 4.9);
  });

  test('is not shown for ever when no view comes', async () => {
    const { sending, answers, later } = sender();
    sending.set(5);
    answers[0]!.ok();
    await settle();
    later.forEach(run => run());
    assert.equal(sending.shown(0), 0);
  });

  test('goes back when it is refused', async () => {
    const { sending, answers, errors, sent } = sender();
    sending.set(5);
    answers[0]!.fail(new Error('no'));
    await settle();
    assert.deepEqual([sending.shown(0), errors.length], [0, 1]);
    sending.set(6);
    assert.deepEqual(sent, [5, 6], 'and can be set again');
  });
});
