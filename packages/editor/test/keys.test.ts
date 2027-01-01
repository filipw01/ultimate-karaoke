// Every shortcut does what creator/docs/features/shortcuts.md says: one entry for each row of the document, in its words.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import { KEY_MAP } from '@uk/editor-model';
import { HELP, keyLabel } from '../src/help.ts';
import { chart, open, pointAt, t } from './helpers.ts';
import type { Opened } from './helpers.ts';

const DUET = chart('P1', ': 0 4 60 a', ': 10 4 60 b', 'P2', ': 0 4 60 a', ': 20 4 64 c');

/** With the note that has this text selected. */
function click(o: Opened, text: string, mod = false): void {
  const note = o.session.stage.editor.chart.notes.find(n => 'syllable' in n && n.syllable.trim() === text);
  assert.ok(note && 'pitch' in note, text);
  const press = { ...pointAt(o.session, note.startBeat + note.duration / 2, note.pitch), mod };
  o.session.pointer.down(press);
  o.session.pointer.up(press);
}

const selected = ({ session }: Opened): string[] => {
  const { selection, chart: { notes } } = session.state.editor;
  return selection.kind === 'notes' ? notes.filter(n => selection.ids.has(n.id)).map(n => ('syllable' in n ? n.syllable.trim() : '-')) : [];
};
const drag = ({ session }: Opened, from: { beat: number; pitch: number }, to: { beat: number; pitch: number }, keys = {}) => {
  const [down, up] = [from, to].map(({ beat, pitch }) => ({ ...pointAt(session, beat, pitch), ...keys }));
  session.pointer.down(down!);
  session.pointer.move(up!);
  session.pointer.up(up!);
};
const seconds = ({ session }: Opened) => Math.round(session.playback.playheadMs / 100) / 10;

/** Until the sound of `FakeAudio` begins after a start. */
const STARTS_MS = 100;

type Check = (o: Opened) => unknown;
const song = (check: Check) => async (): Promise<void> => void await check(await open());
const duet = (check: Check) => async (): Promise<void> => void await check(await open(DUET));
/** With "world" selected. */
const note = (check: Check) => song(o => {
  click(o, 'world');
  return check(o);
});
const playing = (check: Check) => song(async o => {
  o.session.seek(10_000);
  o.key('Space');
  await o.pass(200);
  assert.equal(o.session.state.playing, true);
  return check(o);
});
const changes = (index: number, ...steps: [string, string][]) => note(o => {
  for (const [keys, after] of steps) {
    assert.ok(o.key(keys), keys);
    assert.equal(o.notes()[index], after, keys);
  }
});

const DOCUMENT: Record<string, () => Promise<void>> = {
  'Find | Ctrl/Cmd+F': song(o => {
    assert.ok(o.key('Mod+F'));
    o.session.setQuery('GA');
    assert.equal(o.session.matches().length, 1);
    assert.equal(o.session.state.find?.asked, 1);
    o.key('Mod+F', 'find');
    assert.equal(o.session.state.find?.asked, 2);
    o.key('Escape', 'find');
    assert.equal(o.session.state.find, null);
  }),
  'Duet | D': duet(o => {
    o.key('D');
    assert.equal(o.session.state.editor.activeSinger, 2);
    click(o, 'c');
    assert.deepEqual(selected(o), ['c']);
  }),
  'Duet | Ctrl/Cmd+A': duet(o => {
    o.key('Mod+A');
    assert.equal(o.session.state.window, 'selectAll');
    o.key('Escape', 'button');
    assert.equal(o.session.state.window, null);
    o.key('Mod+A');
    o.session.setWhose({ active: false, other: true, linked: false });
    o.key('Enter');
    assert.deepEqual([selected(o), o.session.state.window], [['c'], null]);
  }),
  'Selection | Click': note(o => assert.deepEqual(selected(o), ['world'])),
  'Selection | Ctrl/Cmd+Click': note(o => {
    click(o, 'a', true);
    assert.deepEqual(selected(o), ['world', 'a']);
    click(o, 'world', true);
    assert.deepEqual(selected(o), ['a']);
  }),
  'Selection | Ctrl/Cmd+Drag': song(o => {
    drag(o, { beat: 10, pitch: 61 }, { beat: 22, pitch: 68 }, { mod: true });
    assert.deepEqual(selected(o), ['world', 'a']);
  }),
  'Selection | Ctrl/Cmd+A': song(o => {
    o.key('Mod+A');
    assert.equal(selected(o).length, 5);
  }),
  'Selection | Tab': note(o => {
    o.key('Tab');
    assert.deepEqual([selected(o), o.audio.calls.at(-1)], [['a'], 'tone 65 200']);
  }),
  'Selection | Shift+Tab': note(o => {
    o.key('Shift+Tab');
    assert.deepEqual(selected(o), ['lo']);
  }),
  'Extension & Boundaries | Option+→': song(o => {
    click(o, 'a');
    o.key('Alt+ArrowRight');
    assert.deepEqual(selected(o), ['a', 'gain']);
  }),
  'Extension & Boundaries | Option+←': song(o => {
    click(o, 'gain');
    o.key('Alt+ArrowLeft');
    assert.deepEqual(selected(o), ['a', 'gain']);
  }),
  'Extension & Boundaries | Shift+Option+→': song(o => {
    click(o, 'a');
    click(o, 'gain', true);
    o.key('Alt+Shift+ArrowRight');
    assert.deepEqual(o.notes().slice(4), [': 20 5 65 a', ': 25 3 67 gain_']);
  }),
  'Extension & Boundaries | Shift+Option+←': song(o => {
    click(o, 'a');
    click(o, 'gain', true);
    o.key('Alt+Shift+ArrowLeft');
    assert.deepEqual(o.notes().slice(4), [': 20 3 65 a', ': 23 5 67 gain_']);
  }),
  'Editing | Drag': song(o => {
    drag(o, { beat: 14, pitch: 64 }, { beat: 16, pitch: 66 });
    assert.equal(o.notes()[3], '* 14 4 66 world_');
  }),
  'Editing | Shift+Drag': song(o => {
    drag(o, { beat: 14, pitch: 64 }, { beat: 16, pitch: 66 }, { shift: true });
    assert.equal(o.notes()[3], '* 14 4 64 world_');
  }),
  'Editing | Option+Drag': song(o => {
    o.session.zoomTo(6);
    drag(o, { beat: 14, pitch: 64 }, { beat: 17, pitch: 64 });
    assert.equal(o.notes()[3], '* 16 4 64 world_', 'up to the next note');
    o.key('Mod+Z');
    drag(o, { beat: 14, pitch: 64 }, { beat: 17, pitch: 64 }, { alt: true });
    assert.equal(o.notes()[3], '* 15 4 64 world_');
  }),
  'Editing | ←/→': changes(3, ['ArrowLeft', '* 11 4 64 world_'], ['ArrowRight', '* 12 4 64 world_']),
  'Editing | Shift+←/→': changes(3, ['Shift+ArrowRight', '* 16 4 64 world_'], ['Shift+ArrowLeft', '* 12 4 64 world_']),
  'Editing | ↑': changes(3, ['ArrowUp', '* 12 4 65 world_']),
  'Editing | ↓': changes(3, ['ArrowDown', '* 12 4 63 world_']),
  'Editing | Shift+↑': changes(3, ['Shift+ArrowUp', '* 12 4 76 world_']),
  'Editing | Shift+↓': changes(3, ['Shift+ArrowDown', '* 12 4 52 world_']),
  'Editing | Ctrl/Cmd+←/→': changes(3, ['Mod+ArrowRight', '* 12 5 64 world_'], ['Mod+ArrowLeft', '* 12 4 64 world_']),
  'Editing | Ctrl/Cmd+Shift+←/→': changes(3, ['Mod+Shift+ArrowLeft', '* 11 5 64 world_'], ['Mod+Shift+ArrowRight', '* 12 4 64 world_']),
  'Note Actions | Delete / Backspace': note(o => {
    o.key('Delete');
    assert.equal(o.notes().length, 5);
    click(o, 'a');
    o.key('Backspace');
    assert.equal(o.notes().length, 4);
  }),
  'Note Actions | Enter': note(o => {
    o.key('Enter');
    assert.deepEqual(o.session.state.writing, { id: 3, text: 'world' });
  }),
  'Note Actions | Shift+N': song(o => {
    o.session.pointer.move(pointAt(o.session, 40, 64));
    o.key('Shift+N');
    assert.equal(o.notes().at(-1), ': 40 4 64 word_');
  }),
  'Note Actions | S': note(async o => {
    o.key('E');
    assert.ok(o.session.state.menu);
    o.key('S');
    assert.deepEqual([o.notes().slice(3, 5).map(n => n.slice(0, 9)), o.session.state.menu], [['* 12 2 64', '* 14 2 64'], null]);
  }),
  'Note Actions | G': note(o => {
    o.key('G');
    assert.match(o.notes()[3]!, /^\* 12 12 /);
  }),
  'Note Actions | Shift+G': note(o => {
    o.key('Shift+G');
    assert.equal(o.notes().filter(n => !n.startsWith('-')).length, 4);
  }),
  'Note Actions | P': note(o => {
    o.key('P');
    assert.equal(o.audio.calls.at(-1), 'tone 64 200');
  }),
  'Clipboard & Undo/Redo | Ctrl/Cmd+X': note(o => {
    o.key('Mod+X');
    assert.equal(o.session.state.editor.clipboard?.mode, 'cut');
  }),
  'Clipboard & Undo/Redo | Ctrl/Cmd+C': note(o => {
    o.key('Mod+C');
    assert.equal(o.session.state.editor.clipboard?.mode, 'copy');
  }),
  'Clipboard & Undo/Redo | Ctrl/Cmd+V': note(o => {
    o.key('Mod+C');
    o.session.pointer.move(pointAt(o.session, 40, 64));
    o.key('Mod+V');
    assert.equal(o.notes().at(-1), '* 40 4 64 world_');
  }),
  'Clipboard & Undo/Redo | Ctrl/Cmd+Z': note(o => {
    o.key('ArrowUp');
    o.key('Mod+Z');
    assert.equal(o.notes()[3], '* 12 4 64 world_');
  }),
  'Clipboard & Undo/Redo | Ctrl/Cmd+Shift+Z': note(o => {
    o.key('ArrowUp');
    o.key('Mod+Z');
    o.key('Mod+Shift+Z');
    assert.equal(o.notes()[3], '* 12 4 65 world_');
  }),
  'Clipboard & Undo/Redo | Ctrl/Cmd+S': song(async o => {
    o.key('Mod+S');
    await o.pass(40);
    assert.equal(o.engine.calls.at(-1), 'save');
  }),
  'Tools & Modes | A': song(o => {
    o.key('B');
    o.key('A');
    click(o, 'world');
    assert.deepEqual([o.session.state.tool, o.notes().length], ['select', 6]);
  }),
  'Tools & Modes | B': song(o => {
    o.key('B');
    click(o, 'world');
    assert.deepEqual(o.notes().slice(3, 5), ['* 12 2 64 world', '* 14 2 64 ~_']);
    o.key('Mod+Z');
    assert.deepEqual([o.notes()[3], o.session.state.tool], ['* 12 4 64 world_', 'blade']);
  }),
  'Tools & Modes | N': song(async o => {
    o.key('N');
    assert.deepEqual([o.session.state.snapping, o.session.stage.snapping, o.notes().length], [false, false, 6]);
    o.key('N');
    assert.equal(o.session.state.snapping, true);
  }),
  'Tools & Modes | Shift+B': song(o => {
    o.key('Shift+B');
    assert.equal(o.session.state.editor.aligning, true);
  }),
  'Tools & Modes | Ctrl/Cmd+G': song(o => {
    o.key('Mod+G');
    assert.equal(o.session.state.editor.pickMode, 'gap');
    o.key('Space');
    assert.equal(o.audio.calls.includes('play'), false, 'the grid stands still');
  }),
  'Tools & Modes | Space': song(async o => {
    o.key('Space');
    await o.pass(200);
    assert.equal(o.session.state.playing, true);
    o.key('Space');
    await o.pass(200);
    assert.equal(o.session.state.playing, false);
  }),
  'Tools & Modes | R': song(o => {
    o.key('R');
    assert.ok(o.session.state.editor.loop);
    assert.match(o.audio.calls.at(-1)!, /^loop \d/);
    o.key('R');
    assert.equal(o.audio.calls.at(-1), 'loop off');
  }),
  'Tools & Modes | T': song(async o => {
    o.key('T');
    await o.pass(40);
    assert.deepEqual([o.session.state.singing, o.audio.openMic], [true, 'left|USB mic']);
  }),
  'Tools & Modes | 9': song(o => {
    o.key('9');
    assert.deepEqual([o.session.state.tones, o.audio.plan?.tones.length], [true, 5]);
  }),
  'Tools & Modes | 0': song(o => {
    o.key('0');
    assert.ok(o.session.state.metronome && o.audio.plan!.clicks.length > 10);
  }),
  'Tools & Modes | Escape': note(o => {
    o.key('R');
    o.key('Mod+G');
    o.key('Escape');
    assert.deepEqual([o.session.state.editor.pickMode, selected(o)], [null, ['world']]);
    o.key('Escape');
    assert.deepEqual([selected(o), !!o.session.state.editor.loop], [[], true]);
    o.key('Escape');
    assert.equal(o.session.state.editor.loop, null);
  }),
  'During Playback | Space': playing(async o => {
    o.key('Space');
    await o.pass(200);
    assert.equal(o.session.state.playing, false);
  }),
  'During Playback | ←': playing(o => {
    o.key('ArrowLeft');
    assert.equal(seconds(o), 5.1);
    o.key('Shift+ArrowLeft');
    assert.equal(seconds(o), 4.1);
  }),
  'During Playback | →': playing(o => {
    o.key('ArrowRight');
    assert.equal(seconds(o), 15.1);
    o.key('Shift+ArrowRight');
    assert.equal(seconds(o), 16.1);
  }),
  'During Playback | R': playing(o => {
    o.key('R');
    assert.ok(o.session.state.editor.loop);
  }),
  'During Playback | T': playing(async o => {
    o.key('T');
    await o.pass(40);
    assert.deepEqual([o.session.state.singing, o.session.state.playing], [true, true]);
  }),
  'During Playback | Escape': playing(o => {
    o.key('R');
    o.key('Escape');
    assert.equal(o.session.state.editor.loop, null);
  }),
};

/** What the document doesn't have yet. */
const NEW: Record<string, () => Promise<void>> = {
  'I': song(o => {
    o.session.seek(3000);
    o.key('I');
    assert.deepEqual([o.session.state.editor.range, o.session.state.editor.loop], [{ inBeat: 40, outBeat: null }, null]);
  }),
  'O': song(o => {
    o.session.seek(3000);
    o.key('I');
    o.session.seek(4000);
    o.key('O');
    assert.deepEqual(o.session.state.editor.range, { inBeat: 40, outBeat: 60 });
    o.key('R');
    assert.equal(o.audio.calls.at(-1), 'loop 3000-4000');
    o.key('Mod+/');
    assert.deepEqual([o.audio.calls.at(-1), o.session.state.editor.range], ['loop off', { inBeat: 40, outBeat: 60 }]);
  }),
  'Alt+X': song(o => {
    o.key('I');
    o.key('R');
    o.key('Alt+X');
    assert.deepEqual([o.session.state.editor.range, o.session.state.editor.loop, o.audio.calls.at(-1)], [null, null, 'loop off']);
  }),
  '/': note(async o => {
    o.session.seek(20_000);
    o.key('/');
    await o.pass(STARTS_MS + 200);
    assert.deepEqual([o.session.state.playing, seconds(o)], [true, 0.8], '"world" is at 1.6');
    await o.pass(2300);
    assert.deepEqual([o.session.state.playing, seconds(o)], [false, 20]);
  }),
  'Shift+Z': song(o => {
    const { view } = o.session.stage;
    o.key('Shift+Z');
    assert.equal(o.session.seesWhole, true);
    o.key('Shift+Z');
    assert.deepEqual(o.session.stage.view, view);
  }),
  'Mod+= and Mod+-': song(o => {
    o.key('Mod+=');
    assert.equal(Math.round(o.session.stage.view.zoom), 28);
    o.key('Mod+-');
    assert.equal(Math.round(o.session.stage.view.zoom), 20);
  }),
};

describe('the range, what is around the selection, and zoom', () => {
  for (const [name, check] of Object.entries(NEW)) test(name, check);
});

describe('the document', () => {
  const text = readFileSync(new URL('../../../creator/docs/features/shortcuts.md', import.meta.url), 'utf8');
  const rows = text.split(/^## /m).slice(1).flatMap(section => {
    const title = section.split('\n')[0]!.replace(' (new!)', '');
    return [...section.matchAll(/^\| \*\*(.+?)\*\* \|/gm)].map(([, keys]) => `${title} | ${keys}`);
  });
  test('has no row without a check', () => assert.deepEqual(rows.filter(row => !DOCUMENT[row]), []));
  for (const [row, check] of Object.entries(DOCUMENT)) test(row, check);
});

describe('keys', () => {
  test('a key the editor doesn\'t know, an input method at work and a field are left alone', async () => {
    const o = await open();
    assert.equal(o.key('Q'), false);
    assert.equal(o.key('N', 'page', { isComposing: true }), false);
    assert.equal(o.key('N', 'page', { keyCode: 229 }), false);
    assert.equal(o.key('Delete', 'text'), false);
    assert.equal(o.key('Space', 'button'), false);
    assert.equal(o.key('ArrowLeft', 'slider'), false);
    assert.equal(o.key('R', 'slider'), true);
  });

  test('Space once for each press, also where the web view delivers it twice', async () => {
    const o = await open();
    const plays = () => o.audio.calls.filter(c => c === 'play' || c === 'pause');
    o.key('Space', 'page', { timeStamp: 5000 });
    o.key('Space', 'page', { timeStamp: 5010 });
    o.key('Space', 'page', { timeStamp: 5600, repeat: true });
    assert.deepEqual(plays(), ['play']);
    o.key('Space', 'page', { timeStamp: 6000 });
    assert.deepEqual(plays(), ['play', 'pause']);
  });

  test('a held arrow goes on, a held S splits once', async () => {
    const o = await open();
    click(o, 'world');
    for (const repeat of [false, true, true]) o.key('ArrowRight', 'page', { repeat });
    assert.equal(o.notes()[3], '* 15 4 64 world_');
    for (const repeat of [false, true, true]) o.key('S', 'page', { repeat });
    assert.equal(o.notes().length, 7);
  });

  test('during a drag only Escape counts, and it takes the drag back', async () => {
    const o = await open();
    o.session.pointer.down(pointAt(o.session, 14, 64));
    o.session.pointer.move(pointAt(o.session, 18, 64));
    o.key('Delete');
    o.key('Escape');
    assert.equal(o.notes().length, 6);
    assert.equal(o.session.stage.editor.chart, o.session.state.editor.chart);
    assert.equal(o.notes()[3], '* 12 4 64 world_');
  });

  test('a letter as another keyboard layout types it', async () => {
    const o = await open();
    o.session.keyDown({ key: 'r', code: 'KeyN', ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, repeat: false,
      isComposing: false, keyCode: 0, timeStamp: 9999 }, 'page');
    assert.ok(o.session.state.editor.loop);
  });
});

describe('J, K and L', () => {
  const at = (o: Opened) => Math.round(o.session.playback.playheadMs / 50) * 50;

  test('L plays, then winds on twice as fast with every press; K stops there', async () => {
    const o = await open();
    o.key('L');
    await o.pass(200);
    assert.deepEqual([o.session.state.playing, o.session.state.shuttle, o.audio.calls.at(-1)], [true, 0, 'play']);
    o.key('L');
    await o.pass(40);
    assert.deepEqual([o.session.state.playing, o.session.state.shuttle], [false, 2]);
    const from = at(o);
    await o.pass(1000);
    assert.equal(at(o) - from, 2000);
    assert.match(o.audio.calls.at(-1)!, /^scrub \d/);
    for (let i = 0; i < 4; i++) o.key('L');
    assert.equal(o.session.state.shuttle, 8);
    await o.pass(20);
    o.key('K');
    const stopped = at(o);
    assert.deepEqual([o.session.state.shuttle, o.audio.calls.at(-1)], [0, 'scrub end']);
    await o.pass(1500);
    assert.deepEqual([at(o), o.session.state.playing], [stopped, false]);
  });

  test('J goes back, from wherever it plays, and stops at the beginning', async () => {
    const o = await open();
    o.session.seek(10_000);
    o.key('J');
    await o.pass(1000);
    assert.equal(at(o), 9000);
    o.key('J');
    await o.pass(1000);
    assert.equal(at(o), 7000);
    o.key('L');
    await o.pass(200);
    assert.deepEqual([o.session.state.playing, o.session.state.shuttle], [true, 0], 'L turns round and plays');
    for (let i = 0; i < 4; i++) o.key('J');
    await o.pass(3000);
    assert.deepEqual([at(o), o.session.state.shuttle, o.session.state.playing], [0, 0, false]);
  });

  test('a held key counts once, K alone does nothing, and Space, Esc, a jump and the pointer end it', async () => {
    const o = await open();
    o.key('K');
    assert.equal(o.audio.calls.includes('play'), false);
    for (const end of [() => o.key('Space'), () => o.key('Escape'), () => o.session.seek(20_000), () => o.session.pointer.down(pointAt(o.session, 30, 70)), () => o.key('Mod+F') && o.session.openWindow('tap')]) {
      o.session.openWindow(null);
      o.session.seek(20_000);
      o.key('J');
      o.key('J', 'page', { repeat: true });
      assert.equal(o.session.state.shuttle, -1);
      end();
      assert.equal(o.session.state.shuttle, 0);
      assert.equal(o.audio.calls.includes('scrub end'), true);
      o.session.pointer.cancel();
      await o.pass(200);
      assert.equal(o.session.state.playing, false);
      o.audio.calls.length = 0;
    }
  });

  test('nothing is edited meanwhile, but flags can be put', async () => {
    const o = await open();
    click(o, 'world');
    o.session.seek(20_000);
    o.key('J');
    await o.pass(100);
    o.key('Delete');
    o.key('M');
    assert.deepEqual([o.notes().length, o.session.state.editor.flags.length, o.session.state.shuttle], [6, 1, -1]);
  });
});

test('with nothing selected the arrows move the playhead: a beat, with Shift a second', async () => {
  const o = await open();
  o.session.seek(3020);
  const steps = [];
  for (const keys of ['ArrowRight', 'ArrowRight', 'ArrowLeft', 'Shift+ArrowRight', 'Shift+ArrowLeft']) {
    o.key(keys);
    steps.push(Math.round(o.session.playback.playheadMs));
  }
  assert.deepEqual(steps, [3050, 3100, 3050, 4050, 3050]);
});

describe('the help window', () => {
  const listed = HELP.flatMap(group => group.rows).flatMap(row => row.keys).filter(keys => !keys.endsWith('+'));
  test('has every key of the editor, and no other', () => {
    const known = KEY_MAP.filter(b => (b.place ?? 'editor') === 'editor').flatMap(b => b.keys);
    // With another modifier they do the same, or what the same key does to a note
    const second = new Set(['Mod++', 'Mod+Shift++', 'Shift+D', 'Shift+E', 'Shift+P', 'Mod+ArrowUp', 'Mod+ArrowDown', 'Mod+Shift+ArrowUp', 'Mod+Shift+ArrowDown']);
    assert.deepEqual([...new Set(known)].filter(keys => !second.has(keys) && !listed.includes(keys)), []);
    assert.deepEqual(listed.filter(keys => !known.includes(keys)), []);
  });

  test('keys as words', () => {
    const label = (keys: string, mac = false) => keyLabel(keys, t, mac);
    assert.deepEqual(['Mod+Shift+ArrowLeft', 'Comma', 'Space', 'Alt+ArrowRight', 'Shift+'].map(k => label(k)), ['Ctrl+Shift+←', ',', 'Space', 'Alt+→', 'Shift']);
    assert.deepEqual(['Mod+Shift+ArrowLeft', 'Alt+ArrowRight'].map(k => label(k, true)), ['⌘⇧←', '⌥→']);
  });
});
