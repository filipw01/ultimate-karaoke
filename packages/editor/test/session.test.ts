import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import type { TestContext } from 'node:test';
import { setLoop } from '@uk/editor-model';
import { WORKSHOP_SIZES, notesBottom } from '@uk/editor-view';
import { SPEEDS } from '../src/audio.ts';
import { settingKeys } from '../src/host.ts';
import { chart, open, pointAt, settle, t } from './helpers.ts';
import type { Opened } from './helpers.ts';

const saves = ({ engine }: Opened) => engine.calls.filter(c => c === 'save').length;
const press = (o: Opened, beat: number, pitch: number) => {
  o.session.pointer.down(pointAt(o.session, beat, pitch));
  o.session.pointer.up(pointAt(o.session, beat, pitch));
};
/** Timers of the saving run by hand. */
const byHand = (context: TestContext) => {
  context.mock.timers.enable({ apis: ['setTimeout'] });
  return async (ms: number) => {
    context.mock.timers.tick(ms);
    await settle();
    await settle();
  };
};

describe('opening', () => {
  test('the first time: at GAP, a tenth of the width before it', async () => {
    const { session, audio } = await open();
    const { view } = session.stage;
    assert.equal(session.playback.playheadMs, 1000);
    assert.equal(Math.round(-view.scrollX), 100);
    assert.deepEqual([session.state.source, session.state.volume, session.state.saving], ['vocals', 0.8, 'saved']);
    assert.deepEqual(audio.addresses, { vocals: 'fake://song/vocals', original: 'fake://song/original', instrumental: 'fake://song/instrumental' });
    assert.deepEqual(audio.calls, ['open', 'mix vocals 0.8', 'seek 1000', 'peaks vocals', 'peaks instrumental']);
    assert.ok(session.peaks);
  });

  test('again: as it was left', async () => {
    const first = await open();
    first.session.zoomTo(40);
    first.session.setSource('original');
    first.session.setSpeed(0.5);
    first.session.toggleFollow();
    first.session.seek(20_000);
    const middle = first.session.stage.view;
    await first.session.close();

    const again = await open(undefined, ({ settings }) => {
      for (const [key, value] of first.settings.values) settings.values.set(key, value);
    });
    const { session: { state, playback, stage: { view } }, audio } = again;
    assert.deepEqual([state.zoom, state.source, state.speed, state.follow, playback.playheadMs], [40, 'original', 0.5, 'steady', 20_000]);
    assert.ok(Math.abs(view.scrollX - middle.scrollX) < 1);
    assert.ok(audio.calls.includes('speed 0.5'));
  });

  test('flags and notes the app kept, and hidden tools', async () => {
    const { session } = await open(undefined, ({ settings }) => {
      settings.values.set(settingKeys.flags('song'), JSON.stringify({ flags: [{ timeMs: 2000 }] }));
      settings.values.set(settingKeys.notes('song'), 'check the end');
      settings.values.set(settingKeys.hiddenTools, '["loop","nonsense"]');
    });
    assert.deepEqual([session.state.editor.flags.map(f => f.beat), session.state.editor.sessionNotes, [...session.state.hidden]], [[20], 'check the end', ['loop']]);
  });

  test('a song the engine can\'t give is refused; no sound only says so', async () => {
    await assert.rejects(open(undefined, ({ engine }) => (engine.failure = 'gone')), /gone/);
    const o = await open(undefined, ({ audio }) => (audio.failure = 'no device'));
    assert.deepEqual([o.session.state.sound, o.toast()], ['failed', 'The sound doesn\'t work: no device']);
    o.key('Space');
    assert.equal(o.toast(), t('editor.no_sound'));
    press(o, 14, 64);
    o.key('ArrowUp');
    assert.equal(o.notes()[3], '* 12 4 65 world_');
  });

  test('a song without vocals plays the full mix', async () => {
    const { session, toast } = await open(undefined, ({ engine }) => (engine.sources = { has_vocals: false, has_original: true }));
    assert.equal(session.state.source, 'original');
    session.setSource('vocals');
    assert.deepEqual([session.state.source, toast()], ['original', t('editor.no_source')]);
  });
});

describe('playing', () => {
  test('the playhead goes on at once and follows the sound; the view turns the page', async () => {
    const o = await open();
    const start = o.session.stage.view.scrollX;
    o.key('Space');
    assert.equal(o.session.state.playing, true);
    await o.pass(1060);
    assert.ok(Math.abs(o.session.playback.playheadMs - 2000) < 25, `${o.session.playback.playheadMs}`);
    assert.equal(o.session.stage.view.scrollX, start);
    await o.pass(3000);
    assert.ok(o.session.stage.view.scrollX > start);
    assert.equal(o.session.moving, true);
  });

  test('at the song\'s end it stops, and Play begins again', async () => {
    const o = await open();
    o.session.seek(59_800);
    o.key('Space');
    await o.pass(500);
    assert.deepEqual([o.session.state.playing, o.session.playback.playheadMs], [false, 60_000]);
    o.key('Space');
    await o.pass(160);
    assert.ok(o.session.playback.playheadMs < 200);
  });

  test('a click puts the playhead there, also while it plays', async () => {
    const o = await open();
    const at = pointAt(o.session, 30, 72);
    o.session.pointer.down(at);
    o.session.pointer.up(at);
    assert.equal(o.session.playback.playheadMs, 2500);
    o.key('Space');
    await o.pass(100);
    o.session.seek(1500);
    assert.equal(o.session.playback.playheadMs, 1500);
    await o.pass(160);
    assert.ok(Math.abs(o.session.playback.playheadMs - 1600) < 25);
  });

  test('what the core refuses is told and the playhead stays where the sound is', async () => {
    const o = await open();
    o.audio.failure = 'lost the device';
    o.key('Space');
    await settle();
    o.session.frame();
    assert.deepEqual([o.session.state.playing, o.toast()], [false, 'The sound doesn\'t work: lost the device']);
  });

  test('loudness, mute, speed; the tones follow the notes', async () => {
    const o = await open();
    o.session.setVolume(0.5);
    o.session.toggleMuted();
    assert.deepEqual(o.audio.mix, { source: 'vocals', song: 0, tones: 0.25, clicks: 0.3 });
    o.session.setVolume(0.6);
    assert.deepEqual([o.session.state.muted, o.audio.mix?.song], [false, 0.6]);
    for (const speed of SPEEDS) o.session.setSpeed(speed);
    assert.equal(o.audio.calls.at(-1), 'speed 1');
    o.session.toggle('tones');
    press(o, 14, 64);
    const plans = () => o.audio.calls.filter(c => c.startsWith('plan')).length;
    assert.equal(plans(), 1);
    o.key('ArrowUp');
    assert.deepEqual([plans(), o.audio.plan?.tones[2]?.pitch], [2, 65]);
    o.session.toggle('tones');
    assert.deepEqual(o.audio.plan, { tones: [], clicks: [] });
    o.key('ArrowUp');
    assert.equal(plans(), 3);
  });

  test('the buttons beside Play go from note to note', async () => {
    const { session } = await open();
    const at = (go: 1 | -1) => (session.seekNote(go), Math.round(session.playback.playheadMs));
    assert.deepEqual([at(1), at(1), at(-1), at(-1), at(-1)], [1200, 1600, 1200, 1000, 1000]);
  });

  test('mute and solo of the vocals and the music say what the sound host plays', async () => {
    const o = await open();
    const { session } = o;
    const mix = () => `${o.audio.mix?.source} ${o.audio.mix?.song}`;
    const heard = () => [session.isTrackHeard('vocals'), session.isTrackHeard('music')];
    await settle();
    assert.equal(session.state.hasMusic, true);
    assert.deepEqual([mix(), heard()], ['vocals 0.8', [true, false]], 'as it opens: the vocals alone');
    session.switchTrack('vocals', 'solo');
    assert.deepEqual([mix(), heard(), session.state.source], ['original 0.8', [true, true], 'original']);
    session.switchTrack('vocals', 'muted');
    assert.deepEqual([mix(), heard()], ['instrumental 0.8', [false, true]]);
    session.switchTrack('music', 'muted');
    assert.deepEqual([mix(), heard()], ['original 0', [false, false]], 'nothing is heard');
    session.switchTrack('vocals', 'muted');
    assert.deepEqual([mix(), heard()], ['vocals 0.8', [true, false]]);
    session.toggleMuted();
    assert.deepEqual([mix(), heard()], ['vocals 0', [false, false]], 'everything is muted');
  });

  test('a song whose music is not there alone: the vocals alone or the whole song', async () => {
    const o = await open(undefined, ({ audio }) => audio.missing.push('instrumental'));
    await settle();
    assert.equal(o.session.state.hasMusic, false);
    o.session.switchTrack('vocals', 'solo');
    assert.equal(o.audio.mix?.source, 'original');
    o.session.switchTrack('music', 'solo');
    assert.deepEqual([o.audio.mix?.source, o.toast(), o.session.state.tracks.music.solo], ['original', t('editor.no_source'), false]);
  });

  test('a folded track gives its room to the notes, and is folded in the next song', async () => {
    const o = await open();
    await settle();
    const below = () => o.session.stage.view.below;
    assert.equal(below(), 44);
    o.session.foldTrack('music');
    assert.equal(below(), 20);
    o.session.foldTrack('vocals');
    assert.deepEqual([o.session.state.waveform, below()], [0, 40]);
    o.session.foldTrack('vocals');
    assert.deepEqual([o.session.state.waveform, below()], [60, 20]);
    await o.session.close();
    const again = await open(undefined, ({ settings }) => o.settings.values.forEach((value, key) => settings.values.set(key, value)));
    await settle();
    assert.equal(again.session.state.musicShown, false);
  });

  test('without sound a note is silent and nothing is complained about', async () => {
    const o = await open(undefined, ({ audio }) => (audio.failure = 'no device'));
    const before = o.audio.calls.length;
    press(o, 14, 64);
    o.session.run({ do: 'playPitch' });
    await settle();
    assert.equal(o.audio.calls.length, before);
  });

  test('a loop set behind the playhead takes playback to its start', async () => {
    const o = await open();
    o.session.seek(3000);
    o.key('Space');
    await o.pass(200);
    o.session.change(editor => setLoop(editor, 0, 20));   // 1000 to 2000 ms
    await o.pass(160);
    const { playing, playheadMs } = o.session.playback;
    assert.ok(playing && playheadMs > 1050 && playheadMs < 1200, `${playheadMs}`);
  });

  test('dragging the loop on the ruler sends it once it changes', async () => {
    const o = await open();
    o.key('R');
    const before = o.audio.calls.filter(c => c.startsWith('loop')).length;
    press(o, 14, 64);
    o.key('ArrowUp');
    assert.equal(o.audio.calls.filter(c => c.startsWith('loop')).length, before);
  });
});

describe('saving', () => {
  test('0.8 seconds after the last change; moving the pointer doesn\'t put it off', async context => {
    const tick = byHand(context);
    const o = await openWithTimers();
    press(o, 14, 64);
    o.key('ArrowUp');
    assert.equal(o.session.state.saving, 'unsaved');
    await tick(700);
    o.key('ArrowUp');
    await tick(700);
    assert.equal(saves(o), 0);
    o.session.pointer.move(pointAt(o.session, 40, 60));
    await tick(150);
    assert.deepEqual([saves(o), o.session.state.saving], [1, 'saved']);
    assert.match(o.engine.songs['song']!.text, /^\* 12 4 66 world $/m);
    await tick(60_000);
    assert.equal(saves(o), 1);
  });

  test('not what is being dragged', async context => {
    const tick = byHand(context);
    const o = await openWithTimers();
    press(o, 14, 64);
    o.key('ArrowUp');
    o.session.pointer.down(pointAt(o.session, 14, 65));
    o.session.pointer.move(pointAt(o.session, 18, 65));
    await tick(900);
    assert.match(o.engine.songs['song']!.text, /^\* 12 4 65 world $/m);
    o.session.pointer.up(pointAt(o.session, 18, 65));
    assert.equal(o.session.state.saving, 'unsaved');
    await tick(900);
    assert.match(o.engine.songs['song']!.text, /^\* 16 4 65 world $/m);
  });

  test('one at a time; what changed meanwhile goes after it', async context => {
    const tick = byHand(context);
    const o = await openWithTimers();
    const ready: (() => void)[] = [];
    o.session.song.setBackupRule({ auto: false });
    o.engine.wait = () => new Promise(done => ready.push(done));
    press(o, 14, 64);
    o.key('ArrowUp');
    await tick(900);
    o.key('ArrowUp');
    await tick(900);
    assert.equal(saves(o), 1);
    ready.shift()!();
    await tick(0);
    assert.equal(saves(o), 2);
    ready.shift()!();
    await tick(0);
    assert.equal(o.session.state.saving, 'saved');
    assert.match(o.engine.songs['song']!.text, /^\* 12 4 66 world $/m);
  });

  test('a failure is told once and tried again every ten seconds', async context => {
    const tick = byHand(context);
    const o = await openWithTimers();
    o.engine.failure = 'disk full';
    press(o, 14, 64);
    o.key('ArrowUp');
    await tick(900);
    assert.deepEqual([o.session.state.saving, o.toast()], ['failed', 'Saving failed: disk full']);
    const told = o.session.state.toast!.id;
    await tick(10_000);
    assert.deepEqual([saves(o), o.session.state.toast!.id], [2, told]);
    o.engine.failure = null;
    await tick(10_000);
    assert.deepEqual([saves(o), o.session.state.saving], [3, 'saved']);
  });

  test('flags and session notes go to the app, not to the engine', async context => {
    const tick = byHand(context);
    const o = await openWithTimers();
    o.session.writeNotes('look at line 3');
    await tick(900);
    assert.deepEqual([saves(o), o.settings.values.get(settingKeys.notes('song'))], [0, 'look at line 3']);
  });

  test('leaving saves first; if that fails the song stays open unless the user leaves anyway', async () => {
    const o = await open();
    press(o, 14, 64);
    o.key('ArrowUp');
    o.engine.failure = 'disk full';
    assert.equal(await o.session.close(), false);
    assert.equal(o.audio.calls.includes('close'), false);
    o.engine.failure = null;
    assert.equal(await o.session.close(), true);
    assert.match(o.engine.songs['song']!.text, /^\* 12 4 65 world $/m);
    assert.equal(o.audio.calls.at(-1), 'close');

    const other = await open();
    press(other, 14, 64);
    other.key('ArrowUp');
    other.engine.failure = 'disk full';
    assert.equal(await other.session.close({ anyway: true }), true);
  });

  test('a song that was only looked at isn\'t saved', async () => {
    const o = await open();
    press(o, 14, 64);
    await o.session.close();
    assert.equal(saves(o), 0);
  });

  /** `open` waits with setImmediate, which goes on. */
  const openWithTimers = () => open();
});

describe('as text', () => {
  const text = (o: Opened) => o.engine.songs['song']!.text;
  const edited = chart(': 0 4 62 new_');

  test('becomes the chart, is saved at once and undone in one step', async () => {
    const o = await open();
    o.session.openWindow('text');
    assert.equal(await o.session.applyText(edited), true);
    await settle();
    assert.deepEqual([o.notes(), o.session.state.window, saves(o)], [[': 0 4 62 new_'], null, 1]);
    o.key('Mod+Z');
    assert.equal(o.notes().length, 6);
  });

  test('title, artist, language and tags go to the engine before', async () => {
    const o = await open();
    await o.session.applyText(edited.replace('Song', 'Other').replace('#BPM', '#LANGUAGE:German\n#TAGS:Party, Draft\n#BPM'));
    await settle();
    assert.deepEqual(o.engine.calls.slice(1), ['metadata Band - Other de ', 'tags Party true', 'backup auto', 'save']);
    assert.deepEqual([o.session.state.editor.song.title, o.session.state.editor.song.draft], ['Other', true]);
    assert.match(text(o), /#TITLE:Other/);
  });

  test('the names alone: at once, one after the other, the language only when it changed', async () => {
    const o = await open();
    const { song } = o.session.stage.editor;
    assert.deepEqual(await Promise.all([o.session.rename({ title: 'Other' }), o.session.rename({ artist: 'Ann' }), o.session.rename({ language: 'German' })]), [true, true, true]);
    assert.deepEqual(o.engine.calls.slice(1), ['metadata Band - Other undefined undefined', 'metadata Ann - Other undefined undefined', 'metadata Ann - Other de ']);
    assert.deepEqual(o.session.state.editor.song, { ...song, title: 'Other', artist: 'Ann', language: 'German' });
    assert.equal(await o.session.rename({ title: '' }), false);
    assert.equal(o.toast(), 'A song needs a title and an artist');
    Object.assign(o.engine, { updateMetadata: async () => { throw new Error('no disk'); } });
    assert.equal(await o.session.rename({ title: 'Third' }), false);
    assert.deepEqual([o.session.state.editor.song.title, o.toast()], ['Other', 'Saving failed: no disk']);
  });

  test('refused: the window stays open and nothing changes', async () => {
    const o = await open();
    o.session.openWindow('text');
    assert.equal(await o.session.applyText('#TITLE:x\nE'), false);
    assert.deepEqual([o.notes().length, o.session.state.window, o.engine.calls], [6, 'text', ['load']]);
    assert.ok(o.toast());
    assert.equal(await o.session.applyText(edited.replace('#BPM', '#LANGUAGE:Klingonese\n#BPM')), false);
    assert.equal(o.toast(), 'This language is not known: Klingonese');
    o.engine.failure = 'no';
    assert.equal(await o.session.applyText(edited.replace('Song', 'Other')), false);
    assert.deepEqual([o.notes().length, o.toast()], [6, 'Saving failed: no']);
  });

  test('unchanged text is nothing to save', async () => {
    const o = await open();
    const { chartText } = await import('@uk/editor-model');
    assert.equal(await o.session.applyText(chartText(o.session.state.editor)), true);
    assert.equal(saves(o), 0);
  });
});

describe('menus, finding, problems', () => {
  test('E: the menu at the note with the syllable to write; one undo step', async () => {
    const o = await open();
    press(o, 14, 64);
    o.key('E');
    assert.deepEqual([o.session.state.menu?.typing, o.session.menu()?.parts[0]?.kind], [true, 'text']);
    for (const typed of ['W', 'Wo', 'Wor ', 'Wor  ']) o.session.typeText(typed);
    assert.equal(o.key('ArrowLeft', 'menuText'), false);
    assert.equal(o.key('Enter', 'menuText'), true);
    assert.deepEqual([o.session.state.menu, o.notes()[3]], [null, '* 12 4 64 Wor_']);
    o.key('Mod+Z');
    assert.equal(o.notes()[3], '* 12 4 64 world_');
  });

  test('writing on the notes: Tab to the next syllable, each one undo step; Escape takes back only its own', async () => {
    const o = await open(chart(': 0 4 60 Hel', ': 4 4 62 lo_', '- 9', '* 12 4 64 world', ': 16 4 65 ~_', ': 20 4 65 a_'));
    const writing = () => o.session.state.writing?.text ?? null;
    press(o, 2, 60);
    o.key('Enter');
    assert.equal(o.key('Enter', 'lyric', { repeat: true }), true);
    assert.equal(writing(), 'Hel', 'the key that opened it, still held');
    o.session.typeLyric('Hal');
    assert.equal(o.key('ArrowLeft', 'lyric'), false);
    o.key('Tab', 'lyric');
    assert.deepEqual([writing(), o.notes()[0]], ['lo', ': 0 4 60 Hal']);
    o.session.typeLyric('li');
    o.key('Tab', 'lyric');
    assert.equal(writing(), 'world');
    o.key('Tab', 'lyric');
    assert.equal(writing(), 'a', 'past the held note');
    o.key('Shift+Tab', 'lyric');
    o.session.typeLyric('nothing');
    o.key('Escape', 'lyric');
    const typed = [': 0 4 60 Hal', ': 4 4 62 li_', '- 9', '* 12 4 64 world', ': 16 4 65 ~_', ': 20 4 65 a_'];
    assert.deepEqual([writing(), o.notes(), o.session.state.editor.history.undo.length], [null, typed, 2]);
    o.key('Mod+Z');
    assert.deepEqual(o.notes().slice(0, 2), [': 0 4 60 Hal', ': 4 4 62 lo_']);
  });

  test('a double click opens it, on the note or its syllable below; a press elsewhere, a command and closing keep what was typed', async () => {
    for (const end of [(o: Opened) => press(o, 40, 64), (o: Opened) => o.session.run({ do: 'find' }), (o: Opened) => o.session.close()]) {
      const o = await open();
      press(o, 14, 64);
      o.session.pointer.twice(pointAt(o.session, 14, 64));
      assert.deepEqual(o.session.state.writing, { id: 3, text: 'world' });
      o.session.pointer.wheel({ ...pointAt(o.session, 14, 64), deltaX: 30, deltaY: 0, shift: false, mod: false });
      o.session.typeLyric('word');
      await end(o);
      assert.deepEqual([o.session.state.writing, o.notes()[3]], [null, '* 12 4 64 word_']);
    }
    const o = await open();
    o.session.resize(1000, 600, WORKSHOP_SIZES);
    o.session.pointer.twice({ ...pointAt(o.session, 14, 64), y: notesBottom(o.session.stage.view) + 5 });
    assert.equal(o.session.state.writing?.text, 'world');
    o.key('Escape', 'lyric');
    o.session.useTool('blade');
    o.session.pointer.twice(pointAt(o.session, 14, 64));
    assert.equal(o.session.state.writing, null, 'the blade only cuts');
  });

  test('the blade ends with Escape before the selection; snapping is kept for all songs', async () => {
    const o = await open();
    o.key('B');
    press(o, 14, 64);
    o.key('Escape');
    assert.deepEqual([o.session.state.tool, o.session.stage.blade, o.session.state.editor.selection.kind], ['select', false, 'notes']);
    o.key('N');
    const kept = (await o.settings.read(settingKeys.snapping))!;
    const again = await open(undefined, ({ settings }) => void settings.write(settingKeys.snapping, kept));
    assert.deepEqual([again.session.state.snapping, again.session.stage.snapping], [false, false]);
  });

  test('a press elsewhere closes it; its entries run commands', async () => {
    const o = await open();
    o.session.pointer.menu(pointAt(o.session, 14, 64));
    assert.equal(o.session.state.menu?.target.on, 'note');
    press(o, 40, 64);
    assert.equal(o.session.state.menu, null);
    o.session.pointer.menu(pointAt(o.session, 40, 64));
    const add = o.session.menu()!.parts.flatMap(p => (p.kind === 'entries' ? p.entries : [])).find(e => e.text.key === 'editor.add_note')!;
    o.session.act(add.action);
    assert.equal(o.notes().at(-1)?.slice(0, 9), ': 40 4 64');
  });

  test('find goes round the matches and brings them to the middle', async () => {
    const o = await open(chart(': 0 4 60 la_', ': 400 4 60 la_', ': 800 4 60 la_'));
    o.session.openFind();
    o.session.setQuery('la');
    o.key('Enter', 'find');
    const { view } = o.session.stage;
    assert.ok(Math.abs(400 * view.zoom - view.scrollX - 500) < 1);
    o.key('Shift+Enter', 'find');
    o.key('Shift+Enter', 'find');
    assert.equal(o.session.state.find?.index, 2);
    o.key('Escape');
    assert.equal(o.session.state.find, null);
  });

  test('the next problem: selected, seen, told, the playhead there', async () => {
    const o = await open(chart(': 0 4 60 a', ': 2 4 60 b', ': 900 4 60 _'));
    o.session.nextProblem();
    assert.equal(o.toast(), '1/2: Notes overlap');
    o.session.nextProblem();
    assert.equal(o.toast(), '2/2: A note has no syllable');
    assert.equal(o.session.playback.playheadMs, 46_000);
    const { view } = o.session.stage;
    assert.ok(900 * view.zoom - view.scrollX < view.width);
  });

  test('the toolbar\'s layout is kept for all songs', async () => {
    const o = await open();
    o.session.toggleTool('loop');
    assert.equal(o.settings.values.get(settingKeys.hiddenTools), '["loop"]');
    o.session.showAllTools();
    assert.equal(o.settings.values.get(settingKeys.hiddenTools), '[]');
  });

  test('GAP is picked near the left edge, and the notes stay where they sound', async () => {
    const o = await open(chart(': 400 4 60 la_'));
    o.session.seek(21_000);
    o.key('Mod+G');
    assert.ok(Math.abs(o.session.stage.view.scrollX + 300) < 1);
  });
});
