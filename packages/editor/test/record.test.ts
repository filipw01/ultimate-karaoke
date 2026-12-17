/** A silenced part is sung again. */
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { cleanupById, deleteSelected, moveCleanup, setRecorded } from '@uk/editor-model';
import { DEFAULT_THEME } from '@uk/editor-view';
import { LINES, chart, open, settle } from './helpers.ts';
import type { Opened } from './helpers.ts';

/** With the part from 5 to 7 s silenced, or another one, and its panel open. */
async function openToRecord([start_ms, end_ms] = [5000, 7000]): Promise<Opened & { id: number }> {
  const o = await open(chart(...LINES), ({ engine }) => {
    Object.assign(engine.songs['song']!, { edited: [], cleanup: [{ start_ms, end_ms, patched: false }] });
  });
  const { id } = o.session.state.editor.chart.cleanup[0]!;
  o.session.record.open(id);
  await settle();
  return { ...o, id };
}
const record = (o: Opened) => o.session.state.record;
const vocals = (o: Opened) => o.engine.songs['song']!.edited;
const calls = (o: Opened) => o.engine.calls.filter(call => /^(vocal|save|words|notes)/.test(call));

/** Four seconds before the part, and the part. */
async function sing(o: Opened, ms = 6000): Promise<void> {
  void o.session.record.start();
  await settle();
  await o.pass(ms + 100);
}

describe('a silenced part is sung again', () => {
  test('from its menu: the part is looped to practise, the microphone is open', async () => {
    const o = await openToRecord();
    assert.equal(record(o)?.phase, 'ready');
    assert.deepEqual([o.audio.openMic, o.session.state.editor.loop !== null, o.session.playback.playheadMs], ['left|USB mic', true, 5000]);
    assert.deepEqual(o.session.scene(DEFAULT_THEME).recording, { id: o.id, running: false });
    o.key('Escape');
    await settle();
    assert.deepEqual([record(o), o.audio.openMic], [null, null]);
    assert.deepEqual(calls(o), [], 'nothing is written');
  });

  test('four seconds before it the song begins, counting down; then the take is there with its words', async () => {
    const o = await openToRecord();
    void o.session.record.start();
    await o.pass(1000);
    assert.equal(o.audio.calls.filter(c => c.startsWith('record'))[0], 'record 5000-7000 after 4000 at 1');
    assert.ok(Math.abs(o.session.leadInMs - 3000) < 100, String(o.session.leadInMs));
    assert.equal(o.session.scene(DEFAULT_THEME).recording?.running, true);
    await o.pass(3200);
    assert.deepEqual([o.session.leadInMs, record(o)?.phase], [0, 'recording']);
    await o.pass(2000);
    assert.deepEqual([record(o)?.phase, await record(o)?.take?.sound.text()], ['review', '5000+2000']);
    assert.deepEqual([record(o)?.words, record(o)?.hyphenated, record(o)?.doing], ['hel-lo world', true, null]);
    assert.equal(o.session.state.playing, false);
    assert.deepEqual(vocals(o), [], 'not used yet');
  });

  test('near the song\'s start the countdown begins before it', async () => {
    const o = await openToRecord([1000, 2000]);
    void o.session.record.start();
    await o.pass(500);
    assert.ok(Math.abs(o.session.leadInMs - 3500) < 100, String(o.session.leadInMs));
    assert.equal(o.session.playback.playheadMs, 0);
    await o.pass(4700);
    assert.equal(record(o)?.phase, 'review');
  });

  test('used: it takes the part\'s place in the edited vocals and is heard', async () => {
    const o = await openToRecord();
    await sing(o);
    await o.session.record.use();
    await settle();
    assert.deepEqual(vocals(o), ['splice 5000-7000']);
    assert.deepEqual(o.engine.songs['song']!.cleanup, [{ start_ms: 5000, end_ms: 7000, patched: true }]);
    assert.deepEqual([record(o), o.session.state.source, o.audio.openMic, o.toast()], [null, 'edited', null, 'The recording is in the edited vocals']);

    // Undo silences the part again, redo brings the recording back
    o.key('Mod+Z');
    await o.session.save();
    o.key('Mod+Shift+Z');
    await o.session.save();
    assert.deepEqual(vocals(o), ['splice 5000-7000', 'mute 5000-7000', 'splice 5000-7000']);
  });

  test('a newer recording of the same part is the one that counts', async () => {
    const o = await openToRecord();
    await sing(o);
    await o.session.record.use();
    o.session.setSpeed(0.5);
    o.session.record.open(o.id);
    await settle();
    await sing(o, 12_000);
    await o.session.record.use();
    assert.deepEqual(vocals(o), ['splice 5000-7000', 'splice 5000-7000 at 0.5']);
    assert.equal(o.session.state.speed, 0.5);
  });

  test('used with notes: the words are in the other panel, which listens to the recording', async () => {
    const o = await openToRecord();
    await sing(o);
    await o.session.record.use({ notes: true });
    await settle();
    const { regenerate } = o.session.state;
    assert.deepEqual([record(o), regenerate?.words, regenerate?.source, regenerate?.range.startMs], [null, 'hel-lo world', 'edited', 5000]);
    await o.session.regenerate.generate();
    assert.equal(calls(o).filter(c => c.startsWith('notes'))[0], 'notes 5000-7000 auto edited');
  });

  test('while it records, Space stops and keeps, Escape throws away, and every other key waits', async () => {
    const o = await openToRecord();
    void o.session.record.start();
    await o.pass(4200);
    const { editor } = o.session.state;
    for (const keys of ['L', 'M', 'Mod+Z', 'ArrowUp', 'Delete', '9']) assert.equal(o.key(keys), true, keys);
    assert.deepEqual([o.session.state.editor, record(o)?.phase], [editor, 'recording']);
    o.key('Space');
    await o.pass(40);
    assert.equal(record(o)?.phase, 'review');
    assert.equal(await record(o)?.take?.sound.text(), '5000+1580', 'each key took 200 ms');

    o.session.record.again();
    assert.deepEqual([record(o)?.phase, record(o)?.take], ['ready', null]);
    void o.session.record.start();
    await o.pass(5000);
    o.key('Escape');
    await o.pass(40);
    assert.deepEqual([record(o)?.phase, record(o)?.error, vocals(o)], ['ready', null, []]);
  });

  test('a take with gaps is refused, a microphone pulled out ends it; then it can be sung again', async () => {
    const o = await openToRecord();
    o.audio.gaps = true;
    await sing(o);
    assert.deepEqual([record(o)?.phase, record(o)?.take, record(o)?.error?.args], ['ready', null, ['The recording has gaps']]);
    o.audio.gaps = false;
    o.audio.mics.push({ id: 'built-in', name: 'Built-in', isDefault: false });
    void o.session.record.start();
    await o.pass(5000);
    o.audio.unplug('left|USB mic');
    await o.pass(40);
    assert.deepEqual([record(o)?.phase, record(o)?.error?.args, o.audio.openMic], ['ready', ['The microphone was unplugged'], 'built-in']);
    await sing(o);
    assert.equal(record(o)?.phase, 'review');
  });

  test('the take can be heard, and stopped', async () => {
    const o = await openToRecord();
    await sing(o);
    void o.session.record.listen();
    await settle();
    assert.equal(record(o)?.playing, true);
    void o.session.record.listen();
    await settle();
    assert.equal(record(o)?.playing, false);
    void o.session.record.listen();
    await o.pass(2100);
    assert.equal(record(o)?.playing, false);
  });

  test('what isn\'t saved is tried again with the next save', async () => {
    const o = await openToRecord();
    await sing(o);
    o.engine.failure = 'The disk is full';
    await o.session.record.use();
    assert.deepEqual([record(o)?.phase, record(o)?.error?.key], ['review', 'editor.not_saved']);
    o.engine.failure = null;
    assert.equal(await o.session.save(), true);
    assert.deepEqual(vocals(o), ['splice 5000-7000']);
  });

  test('words that aren\'t heard are no reason not to use it', async () => {
    const o = await openToRecord();
    o.engine.heard = [];
    await sing(o);
    assert.deepEqual([record(o)?.words, record(o)?.error?.key], ['', 'editor.words_none']);
    await o.session.record.use();
    assert.deepEqual(vocals(o), ['splice 5000-7000']);
  });

  test('a part moved or deleted meanwhile, and another panel, end it', async () => {
    const o = await openToRecord();
    await sing(o);
    o.session.change(e => moveCleanup(e, o.id, 'start', 500));
    assert.deepEqual([record(o)?.phase, record(o)?.passage.startMs], ['ready', cleanupById(o.session.state.editor, o.id)!.startMs]);
    o.session.toggleDownbeatPanel();
    assert.deepEqual([record(o), o.session.state.downbeatPanel], [null, true]);
    o.session.record.open(o.id);
    assert.deepEqual([record(o)?.id, o.session.state.downbeatPanel], [o.id, false]);
    o.session.change(e => deleteSelected({ ...e, selection: { kind: 'cleanup', id: o.id } }));
    assert.equal(record(o), null);
  });

  test('a recording of an earlier session that is undone in this one stays silent', async () => {
    const o = await openToRecord();
    o.session.record.close();
    o.session.change(e => setRecorded(e, o.id, true));
    await o.session.save();
    assert.deepEqual(vocals(o), [], 'there is no take to write');
  });

  test('singing along and recording don\'t share the microphone', async () => {
    const o = await openToRecord();
    o.session.record.close();
    o.key('M');
    await settle();
    assert.equal(o.session.state.singing, true);
    o.session.record.open(o.id);
    await settle();
    assert.deepEqual([o.session.state.singing, o.audio.openMic], [false, 'left|USB mic']);
    assert.equal(await o.session.close(), true);
    await settle();
    assert.equal(o.audio.openMic, null);
  });
});
