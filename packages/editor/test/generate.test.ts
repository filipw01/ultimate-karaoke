import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { addCleanup, loopMs, setNoteType } from '@uk/editor-model';
import { LINES, chart, open, say, settle, t } from './helpers.ts';
import type { Opened } from './helpers.ts';

const PASSAGE = { startMs: 2000, endMs: 3000, of: 'loop' } as const;
const asked = (o: Opened) => o.engine.calls.filter(call => /^(words|hyphenate|notes|vibrato|vocal)/.test(call));
const english = chart(...LINES).replace('#BPM', '#LANGUAGE:English\n#BPM');

describe('the words and notes of a passage', () => {
  test('recognized, divided, made into notes: one undo step', async () => {
    const o = await open(english);
    const before = o.notes();
    o.session.regenerate.open(PASSAGE);
    assert.deepEqual([o.session.state.regenerate?.language, o.session.state.regenerate?.source], ['en', 'vocals']);
    await o.session.regenerate.recognize();
    const now = o.session.state.regenerate!;
    assert.deepEqual([now.words, now.hyphenated, now.confidence, now.doing], ['hel-lo world', true, 0.87, null]);
    await o.session.regenerate.generate();
    assert.deepEqual(asked(o), ['words 2000-3000 en vocals', 'hyphenate en', 'notes 2000-3000 en vocals']);
    assert.deepEqual(o.notes(), [': 0 4 60 Hel', ': 4 4 62 lo_', '- 9', '* 12 4 64 world_', ': 20 5 60 hel', ': 27 5 61 lo_', ': 33 6 62 world_']);
    assert.deepEqual([o.session.state.regenerate, o.toast()], [null, 'New notes: 3']);
    o.key('Mod+Z');
    assert.deepEqual(o.notes(), before);
  });

  test('from the menu of a silenced part: the loop goes there, and the edited vocals are brought up to date first', async () => {
    const o = await open(english);
    o.session.change(e => addCleanup(e, 2000));
    o.session.act({ regenerate: { startMs: 2000, endMs: 2500, of: 'cleanup' } });
    const loop = loopMs(o.session.state.editor)!;
    assert.deepEqual([Math.round(loop.startMs), Math.round(loop.endMs)], [2000, 2500]);
    o.session.regenerate.set({ source: 'edited', hyphenate: false });
    await o.session.regenerate.recognize();
    assert.deepEqual(asked(o), ['vocal create', 'vocal mute 2000-2500', 'words 2000-2500 en edited']);
    assert.deepEqual([o.session.state.regenerate?.words, o.session.state.regenerate?.hyphenated], ['hello world', false]);
  });

  test('words of one\'s own, without listening: divided before notes are made', async () => {
    const o = await open();
    o.session.regenerate.open(PASSAGE);
    assert.equal(o.session.state.regenerate?.language, 'auto');
    o.session.regenerate.set({ words: '  hello world \n\n' });
    await o.session.regenerate.generate();
    assert.deepEqual(asked(o), ['hyphenate en', 'notes 2000-3000 auto vocals']);
    assert.equal(o.notes().length, 7);
  });

  test('what goes wrong is told in the panel, and the notes stay', async () => {
    const o = await open();
    const before = o.notes();
    const error = () => o.session.state.regenerate?.error && say(t, o.session.state.regenerate.error);
    o.session.regenerate.open(PASSAGE);
    o.engine.heard = [' '];
    await o.session.regenerate.recognize();
    assert.equal(error(), 'No words were heard there');
    o.session.regenerate.set({ words: 'hello world' });
    o.engine.failure = 'Out of memory';
    await o.session.regenerate.generate();
    assert.deepEqual([error(), o.session.state.regenerate?.doing, o.notes()], ['That didn\'t work: Out of memory', null, before]);
  });

  test('an answer that comes after closing changes nothing', async () => {
    const o = await open();
    const before = o.notes();
    let go = () => {};
    o.session.regenerate.open(PASSAGE);
    o.session.regenerate.set({ words: 'hello' });
    o.engine.wait = () => new Promise<void>(done => (go = done));
    const making = o.session.regenerate.generate();
    await settle();
    assert.equal(o.session.state.regenerate?.doing, 'notes');
    assert.equal(o.key('Escape'), true);
    o.session.regenerate.open(PASSAGE);
    go();
    await making;
    assert.deepEqual([o.notes(), o.session.state.regenerate?.doing, o.session.state.regenerate?.words], [before, null, '']);
  });
});

describe('a note by its vibrato', () => {
  const id = (o: Opened) => o.session.state.editor.chart.notes.find(n => 'syllable' in n && n.syllable === 'world ')!.id;

  test('the pitches are found and the note is split: one undo step', async () => {
    const o = await open();
    o.session.act({ vibrato: id(o) });
    o.session.vibrato.set({ sensitivity: 'strict' });
    await o.session.vibrato.analyze();
    assert.deepEqual([asked(o), o.session.state.vibrato?.parts.length], [['vibrato 1600-1800 vocals 6'], 4]);
    o.session.vibrato.apply();
    assert.deepEqual(o.notes().slice(3, 7), ['* 12 1 60 world', '* 13 1 62 ~', '* 14 1 60 ~', '* 15 1 61 ~_']);
    assert.deepEqual([o.session.state.vibrato, o.session.state.editor.history.undo.length], [null, 1]);
  });

  test('none found; another choice clears what was found; not for rap', async () => {
    const o = await open();
    const { suggestVibrato } = o.engine;
    Object.assign(o.engine, { suggestVibrato: async () => ({ segments: [] }) });
    o.session.vibrato.open(id(o));
    await o.session.vibrato.analyze();
    assert.equal(say(t, o.session.state.vibrato!.error!), 'No clear vibrato in this note');
    Object.assign(o.engine, { suggestVibrato });
    await o.session.vibrato.analyze();
    o.session.vibrato.set({ sensitivity: 'subtle' });
    assert.deepEqual([o.session.state.vibrato?.parts, o.session.state.vibrato?.error], [[], null]);
    assert.equal(o.key('Escape'), true);
    assert.equal(o.session.state.vibrato, null);
    o.session.change(e => setNoteType({ ...e, selection: { kind: 'notes', ids: new Set([id(o)]), primary: id(o) } as typeof e.selection }, 'rap'));
    o.session.vibrato.open(id(o));
    assert.equal(o.session.state.vibrato, null);
  });

  test('one panel at a time', async () => {
    const o = await open();
    o.session.toggleDownbeatPanel();
    o.session.vibrato.open(id(o));
    assert.equal(o.session.state.downbeatPanel, false);
    o.session.regenerate.open(PASSAGE);
    assert.equal(o.session.state.vibrato, null);
    o.session.toggleDownbeatPanel();
    assert.equal(o.session.state.regenerate, null);
  });
});
