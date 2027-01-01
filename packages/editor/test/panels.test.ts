/** What is open beside the roll, and the song as the TV gets it. */
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { settingKeys } from '../src/host.ts';
import { FIRST_PANELS, readPanels } from '../src/panels.ts';
import { songForTv } from '../src/tv.ts';
import { LINES, chart, open, settle } from './helpers.ts';

test('at first only the inspector is open; what is opened stays so for every song', async () => {
  const o = await open();
  assert.deepEqual(o.session.state.panels, { preview: false, inspector: true });
  o.session.togglePanel('preview');
  o.session.togglePanel('inspector');
  const kept = await o.settings.read(settingKeys.panels);
  const other = await open(undefined, ({ settings }) => void settings.write(settingKeys.panels, kept!));
  assert.deepEqual(other.session.state.panels, { preview: true, inspector: false });
});

test('what cannot be read is as at the first time', () => {
  for (const json of [null, '', '{', 'null', '7', '{"preview":1}']) assert.deepEqual(readPanels(json), FIRST_PANELS);
});

test('the TV gets the lines with their notes', async () => {
  const song = songForTv((await open(chart(...LINES))).session.state.editor, ['Ann', 'Ben']);
  assert.deepEqual(song.voices.map(v => v.lines.map(l => l.notes.map(n => `${n.type} ${n.startBeat} ${n.lengthBeats} ${n.usPitch} ${n.syllable}`))), [[
    ['Normal 0 4 60 Hel', 'Normal 4 4 62 lo '], ['Golden 12 4 64 world ', 'Normal 20 4 65 a', 'Normal 24 4 67 gain '],
  ]]);
  assert.deepEqual([song.lanes.map(l => l.name), song.bpm, song.gapMs, song.timeline], [['Ann'], 300, 1000, { startSec: 0, endSec: 60 }]);
});

test('a duet has a lane for each singer', async () => {
  const song = songForTv((await open(chart('P1', ': 0 4 60 a', ': 10 4 60 b', 'P2', ': 0 4 60 a', ': 20 4 64 c'))).session.state.editor, ['Ann', 'Ben']);
  assert.deepEqual(song.voices.map(v => v.lines.flatMap(l => l.notes.map(n => n.syllable))), [['a', 'b'], ['a', 'c']]);
  assert.deepEqual(song.lanes.map(l => [l.name, l.voice, l.color]), [['Ann', 0, 'blue'], ['Ben', 1, 'red']]);
});

test('a sound that does not answer keeps nobody in the editor', async ({ mock }) => {
  const o = await open();
  mock.timers.enable({ apis: ['setTimeout'] });
  o.audio.close = () => new Promise(() => {});
  let closed = false;
  void o.session.close().then(done => (closed = done));
  for (let i = 0; i < 5; i++) await settle();
  assert.equal(closed, false);
  mock.timers.tick(2000);
  await settle();
  assert.equal(closed, true);
});
