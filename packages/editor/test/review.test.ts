import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { LINES, chart, open, pointAt } from './helpers.ts';
import type { Opened } from './helpers.ts';

const edit = (o: Opened) => {
  o.session.pointer.down(pointAt(o.session, 14, 64));
  o.session.pointer.up(pointAt(o.session, 14, 64));
  o.key('ArrowUp');
};
const since = (o: Opened) => o.engine.calls.filter(call => call !== 'load');
const DRAFT = chart(...LINES).replace('#BPM', '#TAGS:Draft, Party\n#BPM');

describe('draft or done', () => {
  test('is the engine\'s at once, no edit and no undo step', async () => {
    const o = await open(DRAFT);
    assert.equal(o.session.state.editor.song.draft, true);
    assert.equal(await o.session.setStatus({ draft: false }), true);
    const { song, history } = o.session.state.editor;
    assert.deepEqual([song.draft, song.tags, history.undo.length, o.session.state.saving], [false, ['Party'], 0, 'saved']);
    assert.deepEqual(since(o), ['tags undefined false']);
  });

  test('done: the edits are saved before; without one only the status is written', async () => {
    const o = await open(DRAFT);
    edit(o);
    assert.equal(await o.session.markDone(), true);
    assert.deepEqual(since(o).filter(c => !c.startsWith('backup')), ['save', 'tags undefined false']);
    assert.equal(await o.session.markDone(), true);
    assert.equal(since(o).filter(c => c.startsWith('tags')).length, 1);
  });

  test('if saving fails the song stays a draft, and it is told', async () => {
    const o = await open(DRAFT);
    edit(o);
    o.engine.failure = 'The disk is full';
    assert.equal(await o.session.markDone(), false);
    assert.deepEqual([o.session.state.editor.song.draft, o.toast()], [true, 'Saving failed: The disk is full']);
    o.engine.failure = null;
    assert.equal(await o.session.markDone(), true);
  });

  test('a save that is under way is waited for', async () => {
    const o = await open(DRAFT);
    edit(o);
    let go = () => {};
    o.engine.wait = () => new Promise<void>(done => (go = done));
    const saving = o.session.save();
    const status = o.session.setStatus({ draft: false });
    await new Promise(done => setImmediate(done));
    assert.equal(since(o).some(c => c.startsWith('tags')), false);
    o.engine.wait = () => Promise.resolve();
    go();
    assert.deepEqual([await saving, await status], [true, true]);
  });
});

describe('read again', () => {
  test('what the engine has replaces the chart; undo begins anew, flags, notes and the place stay', async () => {
    const o = await open();
    edit(o);
    o.session.writeNotes('listen again');
    o.session.seek(3000);
    const { scrollX } = o.session.stage.view;
    o.engine.songs['song']!.text = chart(': 0 8 72 New');
    assert.equal(await o.session.reload(), true);
    const { editor } = o.session.state;
    assert.deepEqual([o.notes(), editor.history.undo.length, editor.sessionNotes], [[': 0 8 72 New'], 0, 'listen again']);
    assert.deepEqual([o.session.stage.view.scrollX, Math.round(o.session.playback.playheadMs), o.session.state.saving], [scrollX, 3000, 'saved']);
    await o.session.close();
    assert.deepEqual(since(o), []);
  });

  test('if it can\'t be read the old one stays, with its edits', async () => {
    const o = await open();
    edit(o);
    o.engine.failure = 'gone';
    assert.equal(await o.session.reload(), false);
    assert.deepEqual([o.notes()[3], o.toast()], ['* 12 4 65 world_', 'The song can\'t be opened: gone']);
    o.engine.failure = null;
    assert.equal(await o.session.save(), true);
    assert.deepEqual(since(o).filter(c => !c.startsWith('backup')), ['save']);
  });
});
