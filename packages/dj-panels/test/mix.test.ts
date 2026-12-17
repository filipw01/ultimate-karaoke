import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import { valueAfterKey } from '../src/fader.ts';
import { MAX_DB, MIX_KNOB, UNITY_KNOB, knobOfMix, mixOfKnob, mixText, quietText } from '../src/mix.ts';

// As MixScaleTests of Ultrastar DJ.
describe('the MIX knob', () => {
  const near = (a: number, b: number) => assert.ok(Math.abs(a - b) < 1e-3, `${a}, not ${b}`);

  test('is linear up to 100 %, and goes on in dB', () => {
    assert.deepEqual([0, 0.3, 0.48, 0.6].map(mixOfKnob), [0, 0.5, 0.8, 1]);
    near(mixOfKnob(0.8), 10 ** (15 / 20));
    near(mixOfKnob(1), 31.623);
    near(mixOfKnob(5), 31.623);
    assert.equal(mixOfKnob(-1), 0);
  });

  test('snaps to 100 %, and the arrow keys get away from there', () => {
    assert.deepEqual([0.586, 0.614].map(mixOfKnob), [1, 1]);
    assert.ok(mixOfKnob(valueAfterKey(MIX_KNOB, UNITY_KNOB, 'ArrowRight')!) > 1);
    assert.ok(mixOfKnob(valueAfterKey(MIX_KNOB, UNITY_KNOB, 'ArrowLeft')!) < 1);
  });

  test('the arrow keys go all the way and back', () => {
    const presses = (from: number, key: string) => {
      let [mix, count] = [from, 0];
      for (; count < 60; count++) {
        const next = mixOfKnob(valueAfterKey(MIX_KNOB, knobOfMix(mix), key)!);
        if (next === mix) break;
        mix = next;
      }
      return [Number(mix.toFixed(2)), count < 60];
    };
    assert.deepEqual(presses(0, 'ArrowRight'), [31.62, true]);
    assert.deepEqual(presses(10 ** 1.5, 'ArrowLeft'), [0, true]);
  });

  test('is where its mix is', () => {
    for (const mix of [0, 0.25, 0.8, 1, 10 ** (2 / 20), 4, 10 ** 1.5]) near(mixOfKnob(knobOfMix(mix)), mix === 4 ? 10 ** (12 / 20) : mix);
    assert.equal(knobOfMix(1000), 1);
    assert.equal(mixOfKnob(MIX_KNOB.reset), 0.8);
  });

  test('says per cent, above that whole dB', () => {
    assert.deepEqual([0, 0.8, 1, 10 ** (0.5 / 20), 10 ** (11.5 / 20), 10 ** 1.5].map(mixText), ['0 %', '80 %', '100 %', '+1 dB', '+12 dB', '+30 dB']);
  });

  test('has the core\'s measures', () => {
    const rust = readFileSync(new URL('../../../crates/uk-core/src/players/mix_scale.rs', import.meta.url), 'utf8');
    const constant = (name: string) => Number(new RegExp(`const ${name}: f64 = ([\\d.]+)`).exec(rust)![1]);
    assert.deepEqual([constant('MAX_DB'), constant('UNITY_KNOB')], [MAX_DB, UNITY_KNOB]);
  });

  test('which knob to raise', () => {
    assert.deepEqual((['None', 'RaiseMix', 'RaiseGain', undefined] as const).map(quietText), [null, 'audio_input.too_quiet_mix', 'audio_input.too_quiet_gain', null]);
  });
});
