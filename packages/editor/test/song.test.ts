import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { isDuetChart, isNote } from '@uk/chart';
import type { Singer } from '@uk/chart';
import { addCleanup, deleteCleanup, joinCleanup, moveCleanup, namesOf, noteCounts } from '@uk/editor-model';
import { nameOf } from '../src/notices.ts';
import { LINES, chart, open, pointAt, say, settle, t } from './helpers.ts';
import type { Opened } from './helpers.ts';

const edit = (o: Opened) => {
  o.session.pointer.down(pointAt(o.session, 14, 64));
  o.session.pointer.up(pointAt(o.session, 14, 64));
  o.key('ArrowUp');
};
const calls = (o: Opened) => o.engine.calls.filter(call => !['load', 'backup auto', 'backups'].includes(call));
const song = (o: Opened) => o.engine.songs['song']!;

describe('the edited vocals fit the silenced parts', () => {
  const ranges = (...list: [number, number, boolean?][]) => list.map(([start_ms, end_ms, patched = false]) => ({ start_ms, end_ms, patched }));

  test('the first part makes them, a moved one is heard and silenced where it has to be, the last one removes them', async () => {
    const o = await open();
    o.session.change(e => addCleanup(e, 2000));
    const { id } = o.session.state.editor.chart.cleanup[0]!;
    assert.equal(await o.session.save(), true);
    await settle();
    assert.deepEqual(calls(o), ['vocal create', 'vocal mute 2000-2500', 'save']);
    assert.ok(o.session.state.has.has('edited'));
    assert.equal(o.audio.calls.at(-1), 'reload edited');
    assert.deepEqual(song(o).cleanup, ranges([2000, 2500]));

    o.session.change(e => moveCleanup(e, id, 'range', 200));
    o.session.change(e => moveCleanup(e, id, 'range', 100));
    await o.session.save();
    assert.deepEqual(calls(o).slice(3), ['vocal restore 2000-2300', 'vocal mute 2500-2800', 'save'], 'once for both moves');

    o.session.setSource('edited');
    o.session.change(e => deleteCleanup(e, id));
    await o.session.save();
    await settle();
    assert.deepEqual(calls(o).slice(6), ['vocal delete', 'save']);
    assert.deepEqual([o.session.state.source, o.session.state.has.has('edited')], ['vocals', false]);

    o.key('Mod+Z');
    await o.session.save();
    assert.deepEqual(calls(o).slice(8), ['vocal create', 'vocal mute 2300-2800', 'save'], 'undone');
  });

  test('if the engine can\'t write them the chart is saved all the same, and it is tried again', async () => {
    const o = await open();
    const { editVocal } = o.engine;
    Object.assign(o.engine, { editVocal: async () => { throw new Error('no disk'); } });
    o.session.change(e => addCleanup(e, 2000));
    assert.equal(await o.session.save(), false);
    assert.deepEqual([o.session.state.saving, o.toast(), calls(o)], ['failed', 'Saving failed: no disk', ['save']]);
    Object.assign(o.engine, { editVocal });
    assert.equal(await o.session.save(), true);
    assert.deepEqual(calls(o), ['save', 'vocal create', 'vocal mute 2000-2500', 'save']);
  });

  test('a song that has them: nothing is done on opening; without vocals nothing ever', async () => {
    const o = await open(undefined, ({ engine }) => Object.assign(engine.songs['song']!, { edited: [], cleanup: ranges([1000, 2000], [2100, 3000]) }));
    assert.equal(o.session.state.source, 'edited');
    assert.equal(await o.session.save(), true);
    assert.deepEqual(calls(o), []);
    o.session.change(e => joinCleanup(e, e.chart.cleanup[0]!.id));
    await o.session.save();
    assert.deepEqual(calls(o), ['vocal mute 2000-2100', 'save']);

    const bare = await open(undefined, ({ engine }) => (engine.sources = { has_vocals: false }));
    bare.session.change(e => addCleanup(e, 2000));
    await bare.session.save();
    assert.deepEqual(calls(bare), ['save']);
  });

  test('sessions from before: what was cut is heard from the older file, recordings leave the vocals as well', async () => {
    const o = await open(undefined, ({ engine }) => {
      engine.sources = { has_edited_vocal: false, has_original_demucs: true, cleaned_audio_available: true };
      song({ engine } as Opened).cleanup = ranges([1000, 2000, true], [3000, 4000]);
    });
    assert.deepEqual(o.audio.addresses, { vocals: 'fake://song/demucs', edited: 'fake://song/cleaned', original: 'fake://song/original', instrumental: 'fake://song/instrumental' });
    o.session.change(e => deleteCleanup(e, e.chart.cleanup[0]!.id));
    await o.session.save();
    assert.deepEqual(calls(o), ['vocals restore 1000-2000', 'vocal create', 'vocal mute 3000-4000', 'save']);
  });
});

describe('backups', () => {
  test('the first before the first change is saved, the next ones after some minutes of changes', async () => {
    const o = await open();
    const before = song(o).text;
    edit(o);
    await o.session.save();
    edit(o);
    await o.session.save();
    const made = () => o.engine.calls.filter(call => call === 'backup auto').length;
    assert.deepEqual([made(), song(o).backups.map(b => b.text)], [1, [before]]);
    o.wait(10 * 60_000);
    await o.session.save();
    assert.equal(made(), 1, 'nothing changed');
    const saved = song(o).text;
    edit(o);
    await o.session.save();
    assert.deepEqual([made(), song(o).backups[0]!.text], [2, saved]);
  });

  test('off; and if one can\'t be made the song is saved all the same', async () => {
    const o = await open();
    o.session.song.setBackupRule({ auto: false });
    assert.equal(o.settings.values.get('editor.backups'), '{"auto":false,"everyMin":10}');
    edit(o);
    await o.session.save();
    assert.deepEqual(o.engine.calls, ['load', 'save']);

    const again = await open(undefined, ({ settings }) => settings.values.set('editor.backups', '{"everyMin":30,"auto":true}'));
    assert.deepEqual(again.session.state.backupRule, { auto: true, everyMin: 30 });
    Object.assign(again.engine, { createBackup: async () => { throw new Error('no'); } });
    edit(again);
    assert.equal(await again.session.save(), true);
    assert.equal(again.toast(), null);
  });

  test('one of now has the changes in it; restoring keeps what was there as another one', async () => {
    const o = await open();
    const first = o.notes();
    edit(o);
    assert.equal(await o.session.song.backUpNow(), true);
    const changed = o.notes();
    const { backups } = o.session.state;
    assert.deepEqual(backups?.map(b => b.is_auto), [false, true]);
    assert.ok(song(o).backups[0]!.text.includes(' 65 world'));
    assert.equal(await o.session.song.restoreBackup(backups![1]!.ts), true);
    assert.deepEqual([o.notes(), o.session.state.editor.history.undo.length, song(o).backups.length], [first, 0, 3]);
    assert.equal(await o.session.song.restoreBackup(song(o).backups[0]!.ts), true);
    assert.deepEqual(o.notes(), changed);
    assert.equal(await o.session.song.deleteBackup(backups![0]!.ts), true);
    assert.equal(o.session.state.backups?.length, 3);
  });

  test('nothing is replaced while the changes can\'t be saved', async () => {
    const o = await open();
    edit(o);
    o.engine.failure = 'The disk is full';
    assert.equal(await o.session.song.restoreBackup(1), false);
    assert.equal(o.engine.calls.includes('restore'), false);
    assert.deepEqual([o.notes()[3], o.session.state.busy], ['* 12 4 65 world_', false]);
    o.engine.failure = null;
    await o.session.save();
  });
});

describe('tags', () => {
  test('one or several, at once in the file; draft isn\'t one', async () => {
    const o = await open(chart(...LINES).replace('#BPM', '#TAGS:Party\n#BPM'));
    assert.equal(await o.session.song.addTags(' Christmas, party ,Draft'), true);
    assert.deepEqual(o.session.state.editor.song.tags, ['Party', 'Christmas']);
    assert.match(o.toast()!, /^Draft is not a tag/);
    assert.equal(await o.session.song.removeTag('Party'), true);
    assert.deepEqual([song(o).tags, o.session.state.editor.song.draft, o.session.state.editor.history.undo.length], [['Christmas'], false, 0]);
    assert.deepEqual(calls(o), ['tags Party,Christmas undefined', 'tags Christmas undefined']);
    await o.session.song.addTags('christmas');
    assert.equal(calls(o).length, 2, 'it has it');
  });
});

describe('the duet\'s window', () => {
  const DUET = chart('P1', ': 0 4 60 a_', ': 10 4 60 b_', '- 15', ': 20 4 60 c_', 'P2', ': 0 4 60 a_', ': 30 4 64 d_');
  const names = (o: Opened) => [1, 2].map(singer => say(t, nameOf(namesOf(o.session.state.editor), singer as Singer)));
  const isDuet = (o: Opened) => isDuetChart(o.session.state.editor.chart.notes);

  test('makes a duet of a song, both with every note; an empty name is the singer\'s number', async () => {
    const o = await open();
    o.session.openWindow('duet');
    o.session.song.nameSingers('  Ann ', ' ');
    assert.deepEqual([o.session.state.window, isDuet(o), names(o)], [null, true, ['Ann', 'Singer 2']]);
    assert.deepEqual(noteCounts(o.session.state.editor), { 1: 0, 2: 0, both: 5 });
    await o.session.save();
    assert.match(song(o).text, /#P1:Ann\n#P2:Singer 2\n/);
    o.key('Mod+Z');
    assert.equal(isDuet(o), false, 'one step back');
  });

  test('renames the singers and changes no note', async () => {
    const o = await open(DUET);
    const { notes } = o.session.state.editor.chart;
    o.session.song.nameSingers('Ann', 'Bob');
    assert.deepEqual([names(o), o.session.state.editor.chart.notes], [['Ann', 'Bob'], notes]);
    assert.deepEqual(noteCounts(o.session.state.editor), { 1: 2, 2: 1, both: 1 });
    o.key('Mod+Z');
    assert.deepEqual(names(o), ['Singer 1', 'Singer 2']);
  });

  test('goes back to the singer who is kept, with what both sing', async () => {
    for (const [keep, left] of [[1, ['a ', 'b ', 'c ']], [2, ['a ', 'd ']]] as const) {
      const o = await open(DUET);
      o.session.song.nameSingers('Ann', 'Bob');
      o.session.openWindow('duet');
      o.session.song.makeSolo(keep);
      assert.deepEqual([o.session.state.window, isDuet(o)], [null, false]);
      assert.deepEqual(o.session.state.editor.chart.notes.filter(isNote).map(n => n.syllable), left);
      await o.session.save();
      assert.doesNotMatch(song(o).text, /#P1|#P2|^P[12]$/m);
      o.key('Mod+Z');
      assert.deepEqual([isDuet(o), names(o)], [true, ['Ann', 'Bob']]);
    }
  });
});

describe('USDB\'s chart', () => {
  const found = { id: 7, artist: 'Band', title: 'Song', edition: '', language: 'English', creator: 'Ann', year: '', golden_notes: true, views: 12, url: '', score: 1 };

  test('is offered on opening; taking it saves before and begins anew', async () => {
    const o = await open(undefined, ({ engine }) => (engine.usdb = [found, { ...found, id: 8 }]));
    assert.deepEqual([o.session.state.offered.length, o.session.state.chosen?.id], [2, 7]);
    edit(o);
    o.session.song.choose(8);
    assert.equal(await o.session.song.useUsdb(), true);
    assert.deepEqual(calls(o), ['save', 'usdb 8']);
    assert.deepEqual([o.notes(), o.session.state.offered, o.session.state.saving], [['* 0 8 72 USDB'], [], 'saved']);
  });

  test('can be refused; without an answer nobody is told', async () => {
    const o = await open(undefined, ({ engine }) => (engine.usdb = [found]));
    o.session.song.refuseUsdb();
    assert.deepEqual([o.session.state.offered, o.session.state.chosen], [[], null]);
    const offline = await open(undefined, ({ engine }) => Object.assign(engine, { findUsdbCharts: async () => { throw new Error('offline'); } }));
    assert.deepEqual([offline.toast(), offline.session.state.offered], [null, []]);
  });
});

describe('the song\'s folder', () => {
  test('video and pictures', async () => {
    const o = await open();
    o.session.openWindow('files');
    await settle();
    assert.deepEqual([o.session.state.files?.output.path, o.session.song.picture('cover')], ['/songs/Band - Song', null]);
    assert.equal(await o.session.song.saveVideo({ include: true, url: ' https://youtu.be/x ', gapSec: -1.5 }), true);
    await settle();
    assert.equal(o.session.state.files?.output.video_gap, -1.5);
    assert.equal(await o.session.song.setPicture('cover', new Blob(['x'])), true);
    assert.match(o.session.song.picture('cover')!, /^blob:/);
    assert.equal(o.session.song.picture('background'), null);
    await o.session.song.setPicture('cover', null);
    assert.equal(o.session.song.picture('cover'), null);
    assert.deepEqual(calls(o), ['output true https://youtu.be/x -1.5', 'cover', 'delete cover']);
    assert.equal((await o.session.song.searchVideos('Band Song'))?.length, 3);
  });

  test('that it can\'t be written is told once', async () => {
    const o = await open();
    o.engine.folderError = 'The disk is gone';
    edit(o);
    assert.equal(await o.session.save(), true);
    await settle();
    const told = o.session.state.toast!;
    assert.equal(o.toast(), 'The song\'s folder can\'t be written: The disk is gone');
    edit(o);
    await o.session.save();
    await settle();
    assert.equal(o.session.state.toast, told);
  });
});
