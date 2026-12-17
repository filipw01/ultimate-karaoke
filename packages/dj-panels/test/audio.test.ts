import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import type { DjMicView, Mic } from '../src/audio-host.ts';
import { MicTests, djMicTip, gainText, micKey, micOf, mixLevel, noteText } from '../src/microphone.ts';
import { isOnlySystem, outputChoices, shownKey } from '../src/output.ts';
import { FakeDesk } from '../demo/fakes.ts';

const now = () => Promise.resolve();

/** Agreed with the core, which has not got it yet. Empty this when it has. */
const AHEAD: readonly string[] = [];

describe('the types are those of crates/uk-app', () => {
  const rust = readFileSync(new URL('../../../crates/uk-app/src/desk/view.rs', import.meta.url), 'utf8');
  const page = readFileSync(new URL('../src/audio-host.ts', import.meta.url), 'utf8');
  const camel = (name: string) => name.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase());
  const fieldsOf = (text: string, start: RegExp, field: RegExp): string[] => {
    const from = text.search(start);
    assert.ok(from >= 0, String(start));
    const body = text.slice(from, text.indexOf('\n}', from));
    return [...body.matchAll(field)].map(m => camel(m[1]!));
  };
  for (const name of ['AudioView', 'AudioInputView', 'PlayerView', 'Mic', 'MicOption', 'CalibrationView', 'AudioOutputView', 'ChosenOutput', 'DjMicView', 'Meter']) {
    test(name, () => {
      const here = fieldsOf(page, new RegExp(`interface ${name} \\{`), /^ {2}readonly (\w+)\??:/gm);
      const there = fieldsOf(rust, new RegExp(`pub struct ${name} \\{`), /^ {4}pub (\w+):/gm);
      const known = (fields: string[]) => fields.filter(field => !AHEAD.includes(field));
      assert.deepEqual(known(here), known(there));
    });
  }
});

describe('what a card says', () => {
  test('notes', () => {
    assert.equal(noteText({ midiNote: 69, frequencyHz: 440 }), 'A4  440 Hz');
    assert.equal(noteText({ midiNote: 60.4, frequencyHz: 267.7 }), 'C4  268 Hz');
    assert.equal(noteText({ midiNote: 11, frequencyHz: null }), 'B-1');
    assert.equal(noteText({ midiNote: null, frequencyHz: null }), '—');
  });

  test('gain', () => assert.deepEqual([3.5, -2, 0, 10].map(gainText), ['+3.5 dB', '-2 dB', '0 dB', '+10 dB']));

  test('the speakers get nothing from below the gate', () => {
    assert.equal(mixLevel({ gated: true, level: 0.5 }, 1), 0);
    assert.equal(mixLevel({ gated: false, level: 0.5 }, 0.8), 0.4);
  });

  test('the DJ\'s microphone: what is in the way', () => {
    const { view } = new FakeDesk();
    const mic: Mic = { deviceId: 'a', side: 'Mono' };
    const tip = (change: Partial<DjMicView>) => djMicTip({ ...view.djMic, mic, canTurnOn: true, ...change });
    assert.equal(tip({ mic: null, canTurnOn: false }), 'dj_mic.choose_first');
    assert.equal(tip({ connecting: true }), 'dj_mic.connecting');
    assert.equal(tip({ canTurnOn: false }), 'dj_mic.off_during_song');
    assert.equal(tip({ on: true }), 'dj_mic.test_tip');
  });

  test('outputs: one that is gone stays to be seen', () => {
    const { view: { output } } = new FakeDesk();
    assert.equal(outputChoices(output.options, output.game).length, 4);
    assert.deepEqual(outputChoices(output.options, { key: 'alsa/jbl|0', name: 'JBL Charge 5', gain: 1, playingKey: '', note: 'JBL Charge 5 is not connected: nothing can be heard.' }).at(-1), { value: 'alsa/jbl|0', label: 'JBL Charge 5' });
    assert.equal(isOnlySystem(output), false);
    const chosen = { key: 'alsa/jbl|0', name: 'JBL', gain: 1, playingKey: 'alsa/tv|0', note: 'JBL is not connected: TV plays until it is back.' };
    assert.deepEqual([shownKey(chosen), shownKey({ ...chosen, playingKey: '' }), shownKey({ ...chosen, playingKey: chosen.key, note: null })], ['alsa/tv|0', 'alsa/jbl|0', 'alsa/jbl|0']);
    assert.equal(isOnlySystem({ ...output, options: [{ key: 'auto|0', label: 'System default' }] }), true);
  });

  test('a microphone as a list entry', () => {
    const { view: { input: { players } } } = new FakeDesk();
    const { micOptions, mic } = players[1]!;
    assert.deepEqual(micOf(micKey(mic), micOptions), mic);
    assert.equal(micOf('', micOptions), null);
    assert.deepEqual(micOptions.filter(option => option.usedBy).map(option => option.label), ['USB Mic — Left', 'USB Mic — Mono (L+R)', ...['Left', 'Right', 'Mono (L+R)'].map(side => `USB Mic (2) — ${side}`)]);
  });
});

describe('testing microphones', () => {
  test('a second press does not forget the first, which is still opening', async () => {
    const asked: (readonly number[])[] = [];
    const answers: (() => void)[] = [];
    const tests = new MicTests(ids => new Promise(done => void (asked.push(ids), answers.push(done))), () => {});
    const first = tests.toggle(1, []);
    const second = tests.toggle(2, []);
    assert.deepEqual(asked, [[1], [1, 2]]);
    assert.ok(tests.isOn(1, []));
    answers.forEach(done => done());
    await Promise.all([first, second]);
    assert.equal(tests.isOn(1, []), false, 'the core says what is open');
    void tests.toggle(1, [1, 2]);
    assert.deepEqual(asked.at(-1), [2]);
  });

  test('one that fails leaves what the core has', async () => {
    const tests = new MicTests(() => Promise.reject(new Error('no')), () => {});
    await assert.rejects(tests.toggle(3, [1]));
    assert.deepEqual([tests.isOn(3, [1]), tests.isOn(1, [1])], [false, true]);
  });
});

describe('the fake core', () => {
  test('a microphone that is pulled out closes and stays in its player\'s list', async () => {
    const desk = new FakeDesk(now);
    await desk.testMics([1, 2, 3]);
    desk.plug(['USB Mic (2)']);
    const { players } = desk.view.input;
    assert.deepEqual(players.map(player => player.open), [false, false, true, false]);
    assert.equal(players[0]!.micOptions.at(-1)!.label, 'USB Mic — Left (not connected)');
  });

  test('a calibration: steps, a result, a failure', async () => {
    const desk = new FakeDesk(now);
    const texts: string[] = [];
    desk.onView(view => void (view.input.calibration && texts.push(view.input.calibration.text)));
    await desk.calibrate(2);
    assert.ok(desk.view.input.players[1]!.calibrated);
    assert.ok(new Set(texts).size > 5);
    desk.hearsNothing = true;
    await desk.calibrate(3);
    assert.match(desk.view.input.calibration!.text, /No tone/);
    await assert.rejects(desk.calibrate(4), /Bind a mic/);
  });

  test('a song takes the microphones', async () => {
    const desk = new FakeDesk(now);
    await desk.setDjMic({ deviceId: 'USB Mic', side: 'Mono' });
    await desk.testMics([1]);
    await desk.toggleDjMic(true);
    desk.setInSong(true);
    assert.deepEqual([desk.view.input.players[0]!.open, desk.view.djMic.on, desk.view.djMic.canTurnOn], [false, false, false]);
  });
});
