import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { pickDownbeat } from '@uk/editor-model';
import { LINES, chart, open, pointAt, pressed, settle } from './helpers.ts';
import type { Opened } from './helpers.ts';

const press = (o: Opened, beat: number, pitch = 64) => {
  o.session.pointer.down(pointAt(o.session, beat, pitch));
  o.session.pointer.up(pointAt(o.session, beat, pitch));
};
const grid = ({ session }: Opened) => [session.state.editor.chart.bpm, session.state.editor.chart.gapMs];

describe('BPM', () => {
  test('a new one: the notes stay where they sound, and Ctrl+Z brings the old one back', async () => {
    const o = await open();
    o.session.setBpm(600);
    assert.deepEqual([grid(o), o.notes()[1], o.toast()], [[600, 1000], ': 8 8 62 lo_', 'BPM is now 600. The notes stay where they sound.']);
    o.key('Mod+Z');
    assert.deepEqual([grid(o), o.notes()[1]], [[300, 1000], ': 4 4 62 lo_']);
  });

  test('a very low one is asked about, too low is refused, nonsense is nothing', async () => {
    const o = await open();
    o.session.setBpm(150);
    assert.deepEqual([grid(o), o.session.state.window, o.session.state.lowBpm], [[300, 1000], 'lowBpm', { bpm: 150, from: null }]);
    o.session.setBpm(150, { sure: true });
    assert.deepEqual([grid(o), o.session.state.window], [[150, 1000], null]);
    o.session.setBpm(99);
    assert.deepEqual([grid(o), o.toast()], [[150, 1000], '99 BPM is too low']);
    o.session.setBpm(NaN);
    assert.deepEqual([grid(o), o.session.state.window], [[150, 1000], null]);
  });
});

describe('the tapper', () => {
  const tapping = async () => {
    const o = await open();
    o.session.openTapper();
    const tapAt = (...times: number[]) => times.forEach(timeStamp => o.session.keyDown({ ...pressed('Enter'), timeStamp }, 'page'));
    return { o, tapAt };
  };

  test('Enter taps, Space plays, everything else is the window\'s', async () => {
    const { o, tapAt } = await tapping();
    tapAt(5000, 5500, 6000);
    assert.equal(o.session.state.taps.length, 3);
    assert.equal(o.session.keyDown({ ...pressed('Enter'), timeStamp: 6500, repeat: true }, 'page'), true);
    tapAt(6010);   // one press that came twice
    assert.equal(o.session.state.taps.length, 3);
    assert.equal(o.key('Space'), true);
    await o.pass(100);
    assert.equal(o.session.state.playing, true);
    assert.deepEqual([o.key('Enter', 'button'), o.key('Escape'), o.key('ArrowUp')], [false, false, false]);
    tapAt(9600);
    assert.equal(o.session.state.taps.length, 1, 'a pause of more than three seconds begins anew');
  });

  test('a multiple of what was tapped becomes the BPM; a low one is asked about and comes back', async () => {
    const { o, tapAt } = await tapping();
    tapAt(5000, 5500, 6000);   // 120
    o.session.useTapped(1);
    assert.deepEqual([o.session.state.window, o.session.state.lowBpm], ['lowBpm', { bpm: 120, from: 'tap' }]);
    o.session.openWindow('tap');
    assert.equal(o.session.state.taps.length, 3);
    o.session.useTapped(4);
    assert.deepEqual([grid(o), o.session.state.window], [[480, 1000], null]);
    o.session.openTapper();
    assert.equal(o.session.state.taps.length, 0);
    o.session.useTapped(4);
    assert.deepEqual(grid(o), [480, 1000]);
  });

  test('the metronome is silent meanwhile', async () => {
    const o = await open();
    o.session.toggle('metronome');
    assert.ok(o.audio.plan!.clicks.length > 0);
    o.session.openTapper();
    assert.deepEqual([o.audio.plan!.clicks.length, o.session.state.metronome], [0, true]);
    o.session.openWindow(null);
    assert.ok(o.audio.plan!.clicks.length > 0);
  });
});

describe('set with a click on the canvas', () => {
  test('GAP, START and END', async () => {
    const o = await open(chart(': 8 4 60 a', ': 16 4 62 b'));
    o.session.pick('start');
    press(o, 4);
    o.session.pick('end');
    press(o, 30);
    const { startSec, endMs } = o.session.state.editor.chart;
    assert.deepEqual([startSec, endMs, o.session.state.editor.pickMode], [1.2, 2500, null]);
    o.session.pick('gap');
    press(o, 8);
    assert.deepEqual([grid(o), o.notes()[0]], [[300, 1400], ': 0 4 60 a']);
  });

  test('again, or Escape, cancels; not while it plays', async () => {
    const o = await open(chart(...LINES));
    const mode = () => o.session.state.editor.pickMode;
    o.session.pick('end');
    o.session.pick('start');
    assert.equal(mode(), 'start');
    o.session.pick('start');
    assert.equal(mode(), null);
    o.session.pick('gap');
    o.key('Escape');
    assert.equal(mode(), null);
    o.key('Space');
    await o.pass(100);
    o.session.pick('gap');
    o.session.toggleAlign();
    assert.deepEqual([mode(), o.session.state.editor.aligning, o.toast()], [null, false, 'Pause first']);
  });

  test('the downbeat; closing its panel cancels the choice and leaves the others', async () => {
    const o = await open();
    o.session.toggleDownbeatPanel();
    o.session.pick('downbeat');
    press(o, 4);
    assert.equal(o.session.state.editor.chart.metronome.anchorBeat, 4);
    o.session.pick('downbeat');
    o.session.toggleDownbeatPanel();
    assert.deepEqual([o.session.state.editor.pickMode, o.session.state.downbeatPanel], [null, false]);
    o.session.toggleDownbeatPanel();
    o.session.pick('end');
    o.session.toggleDownbeatPanel();
    assert.equal(o.session.state.editor.pickMode, 'end');
  });

  test('the clicks follow the downbeat', async () => {
    const o = await open();
    o.session.toggle('metronome');
    o.session.change(editor => pickDownbeat(editor, 4));
    await settle();
    assert.equal(o.audio.plan!.clicks.find(c => c.accent && c.atMs >= 1000)!.atMs, 1200);
  });
});
