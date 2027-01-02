import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import {
  KEY_MAP, addCleanup, addFlag, copy, cut, escape, keyName, keySelection, lookUpKey, runKey, setLoop, togglePick,
} from '../src/index.ts';
import type { EditorState, KeyCommand, KeyContext, KeyPlace } from '../src/index.ts';
import { open, select, selected, show } from './helpers.ts';

const solo = open([': 0 4 60 a', ': 4 4 62 b_', '- 9', ': 12 4 64 c']);
const duet = open(['P1', ': 0 4 60 a', 'P2', ': 2 4 72 b']);
const context: KeyContext = { playheadBeat: 1, hover: null, step: 1, visible: { from: 0, to: 100 } };

const note = select(solo, 0);
const notes = select(solo, 0, 1);
const line = select(solo, 2);
const flag = addFlag(solo, 20);
const range = addCleanup(solo, 3000);

const command = (state: EditorState, keys: string, playing = false, place: KeyPlace = 'editor') =>
  lookUpKey(state, keys, { playing, place });

const press = (state: EditorState, keys: string, changes: Partial<KeyContext> = {}) => {
  const found = command(state, keys);
  assert.ok(found, `${keys} has no command`);
  const next = runKey(state, found, { ...context, ...changes });
  assert.ok(next, `${keys} is for the view`);
  return next;
};

test('key names', () => {
  const name = (key: string, code: string, ...modifiers: string[]) => keyName({
    key, code, ctrlKey: modifiers.includes('ctrl'), metaKey: modifiers.includes('meta'), altKey: modifiers.includes('alt'),
    shiftKey: modifiers.includes('shift'),
  });
  assert.deepEqual([
    name('z', 'KeyY', 'ctrl'), name('Z', 'KeyZ', 'meta', 'shift'), name(' ', 'Space'), name('<', 'Comma', 'shift'),
    name('ArrowLeft', 'ArrowLeft', 'shift', 'alt'), name('9', 'Digit9'), name('9', 'Numpad9'), name('Enter', 'NumpadEnter'),
  ], ['Mod+Z', 'Mod+Shift+Z', 'Space', 'Shift+Comma', 'Alt+Shift+ArrowLeft', '9', '9', 'Enter']);
});

test('every key is written as keyName gives it, and no binding is hidden by one before it', () => {
  const selections = { none: solo, note, notes, break: line, flag, cleanup: range };
  const names = /^(Mod\+)?(Alt\+)?(Shift\+)?([A-Z0-9]|Arrow(Left|Right|Up|Down)|Space|Tab|Enter|Escape|Delete|Backspace|Comma|Period|[/=+-])$/;
  for (const binding of KEY_MAP) {
    for (const keys of binding.keys) {
      assert.match(keys, names);
      const state = binding.duet ? duet : selections[binding.with?.[0] ?? 'none'];
      assert.deepEqual(command(state, keys, binding.playing === 'only', binding.place), binding.command, keys);
    }
  }
});

test('what is selected', () => {
  assert.deepEqual([solo, note, notes, line, flag, range].map(keySelection), ['none', 'note', 'notes', 'break', 'flag', 'cleanup']);
});

describe('the arrows', () => {
  const table: [EditorState, string, KeyCommand | null][] = [
    [solo, 'ArrowLeft', { do: 'step', beats: -1 }],
    [solo, 'Shift+ArrowRight', { do: 'seek', seconds: 1 }],
    [solo, 'ArrowUp', null],
    [note, 'ArrowLeft', { do: 'move', beats: -1 }],
    [notes, 'Shift+ArrowRight', { do: 'move', beats: 4 }],
    [notes, 'ArrowUp', { do: 'shiftPitch', semitones: 1 }],
    [note, 'Shift+ArrowDown', { do: 'shiftPitch', semitones: -12 }],
    [note, 'Mod+ArrowUp', { do: 'shiftPitch', semitones: 12 }],
    [note, 'Mod+ArrowRight', { do: 'resize', edge: 'right', direction: 1 }],
    [note, 'Mod+Shift+ArrowLeft', { do: 'resize', edge: 'left', direction: -1 }],
    [notes, 'Mod+ArrowRight', null],
    [note, 'Alt+ArrowRight', { do: 'extendSelection', direction: 1 }],
    [notes, 'Alt+Shift+ArrowRight', { do: 'moveBoundary', direction: 1 }],
    [line, 'ArrowRight', { do: 'nudgeBreak', direction: 1 }],
    [flag, 'ArrowLeft', { do: 'nudgeFlag', direction: -1 }],
    [range, 'ArrowRight', { do: 'nudgeCleanup', what: 'range', steps: 1 }],
    [range, 'Shift+ArrowLeft', { do: 'nudgeCleanup', what: 'range', steps: -4 }],
    [range, 'Mod+ArrowRight', { do: 'nudgeCleanup', what: 'end', steps: 1 }],
    [range, 'Mod+Shift+ArrowRight', { do: 'nudgeCleanup', what: 'start', steps: 1 }],
  ];
  for (const [state, keys, expected] of table) {
    test(`${keys} with ${keySelection(state)} selected`, () => assert.deepEqual(command(state, keys), expected));
  }

  test('while playing they seek, whatever is selected', () => {
    for (const state of [solo, note, range]) {
      assert.deepEqual(command(state, 'ArrowLeft', true), { do: 'seek', seconds: -5 });
      assert.deepEqual(command(state, 'Shift+ArrowRight', true), { do: 'seek', seconds: 1 });
    }
  });
});

test('while the song plays nothing is edited', () => {
  const allowed = [
    'Space', 'J', 'K', 'L', 'R', 'Mod+/', 'M', 'T', 'Shift+T', 'V', 'Shift+V', 'Y', 'Comma', 'Period', 'Shift+Comma', 'Shift+Period', 'Mod+F', 'Mod+S',
    'Escape', 'ArrowLeft', 'ArrowRight', 'Shift+ArrowLeft', 'Shift+ArrowRight', 'A', 'B', 'N',
    'I', 'O', 'Alt+X', '/', 'Shift+Z', 'Mod+=', 'Mod++', 'Mod+Shift++', 'Mod+-',
  ];
  const all = new Set(KEY_MAP.filter(b => !b.place).flatMap(b => b.keys));
  assert.deepEqual([...all].filter(keys => command(note, keys, true)).sort(), allowed.sort());
  assert.deepEqual(command(note, 'Escape', true), { do: 'clearLoop' });
});

test('windows have keys of their own', () => {
  assert.deepEqual(command(note, 'Enter', false, 'tapper'), { do: 'tap' });
  assert.deepEqual([command(note, 'Enter'), command(solo, 'Enter')], [{ do: 'writeLyric' }, null]);
  assert.deepEqual(command(note, 'Shift+Tab', false, 'lyric'), { do: 'goToLyric', direction: -1 });
  assert.equal(command(note, 'Delete', false, 'find'), null);
  assert.deepEqual(command(note, 'Escape', true, 'recording'), { do: 'rearmRecording' });
});

describe('running them', () => {
  test('notes', () => {
    assert.equal(show(press(note, 'ArrowRight'))[0], ': 1 4 60 a');
    assert.equal(show(press(note, 'Shift+ArrowUp'))[0], ': 0 4 72 a');
    assert.equal(show(press(note, 'Mod+ArrowRight'))[0], ': 0 5 60 a');
    assert.equal(show(press(select(solo, 1), 'Mod+Shift+ArrowRight'))[1], ': 5 3 62 b_');
    assert.equal(show(press(notes, 'Alt+Shift+ArrowLeft'))[1], ': 3 5 62 b_');
    assert.deepEqual(selected(press(note, 'Alt+ArrowRight')), [0, 1]);
    assert.deepEqual(selected(press(note, 'Tab')), [1]);
    assert.equal(show(press(note, 'G'))[0], ': 0 8 60 ab_');
    assert.equal(show(press(select(solo, 1), 'Shift+G'))[0], ': 0 8 60 ab_');
    assert.deepEqual(show(press(notes, 'Delete')), ['- 9', ': 12 4 64 c']);
  });

  test('S and Mod+B split at the playhead inside the note, else in the middle', () => {
    for (const keys of ['S', 'Mod+B']) assert.equal(show(press(note, keys))[0], ': 0 1 60 a');
    assert.equal(show(press(note, 'S', { playheadBeat: 50 }))[0], ': 0 2 60 a');
  });

  test('M puts one flag at the playhead and leaves the selection', () => {
    const flagged = press(note, 'M', { playheadBeat: 6.4 });
    assert.deepEqual([flagged.flags.map(f => f.beat), selected(flagged)], [[6], [0]]);
    assert.equal(press(flagged, 'M', { playheadBeat: 5.8 }), flagged);
  });

  test('Shift+N puts a note under the mouse', () => {
    assert.ok(show(press(solo, 'Shift+N', { hover: { beat: 30.2, pitch: 65 } })).includes(': 30 4 65 word_'));
    assert.equal(press(solo, 'Shift+N'), solo);
  });

  test('flag, line break, cleanup range: the arrows go by grid lines', () => {
    const far = { step: 4 };
    assert.equal(press(flag, 'ArrowRight', far).flags[0]?.beat, 24);
    assert.deepEqual(show(press(line, 'ArrowLeft', far)).filter(l => l.startsWith('-')), ['- 4']);
    assert.equal(press(range, 'Shift+ArrowRight', far).chart.cleanup[0]?.startMs, 3800);
    assert.deepEqual([press(flag, 'Delete').flags, press(range, 'Backspace').chart.cleanup, show(press(line, 'Delete')).length], [[], [], 3]);
  });

  test('clipboard, undo, all, the singer', () => {
    assert.equal(show(press(copy(note), 'Mod+V', { hover: { beat: 30, pitch: 0 } })).at(-1), ': 30 4 60 a');
    assert.equal(press(note, 'Mod+X').clipboard?.mode, 'cut');
    assert.equal(press(note, 'Mod+C').clipboard?.mode, 'copy');
    assert.equal(show(press(press(press(note, 'ArrowRight'), 'Mod+Z'), 'Mod+Shift+Z'))[0], ': 1 4 60 a');
    assert.deepEqual(selected(press(solo, 'Mod+A')), [0, 1, 3]);
    assert.deepEqual(command(duet, 'Mod+A'), { do: 'askSelectAll' });
    assert.equal(press(duet, 'D').activeSinger, 2);
    assert.equal(command(solo, 'D'), null);
    assert.deepEqual(selected(press(solo, 'Y')), [0]);
  });

  test('I and O mark at the playhead, Alt+X clears, also what a Mac types for it', () => {
    const marked = press(press(solo, 'I', { playheadBeat: 20 }), 'O', { playheadBeat: 40 });
    assert.deepEqual(marked.range, { inBeat: 20, outBeat: 40 });
    assert.equal(press(marked, 'Alt+X').range, null);
    assert.equal(keyName({ key: '≈', code: 'KeyX', ctrlKey: false, metaKey: false, altKey: true, shiftKey: false }), 'Alt+X');
  });

  test('loop, picking, grid alignment', () => {
    assert.deepEqual(press(solo, 'R').loop, { startBeat: 1, endBeat: 9 });
    assert.deepEqual(['Mod+G', 'Mod+E'].map(keys => press(solo, keys).pickMode), ['gap', 'end']);
    const aligning = press(solo, 'Shift+B');
    assert.deepEqual([aligning.aligning, press(aligning, 'Shift+B').aligning, escape(aligning).aligning], [true, false, false]);
  });

  test('Escape ends one thing after the other', () => {
    let state = togglePick(cut(select(setLoop(solo, 0, 20), 0)), 'gap');
    const seen = [];
    for (let i = 0; i < 4; i++) {
      state = escape(state);
      seen.push([state.pickMode, state.clipboard?.mode ?? null, selected(state), state.loop !== null]);
    }
    assert.deepEqual(seen, [[null, 'cut', [0], true], [null, null, [0], true], [null, null, 'none', true], [null, null, 'none', false]]);
    assert.equal(escape(state), state);
    assert.equal(selected(escape(flag)), 'none');
  });

  test('what the view has to do is left to it', () => {
    for (const keys of ['Space', 'Comma', 'Mod+S', 'Mod+F', 'E', 'P', 'T', 'J', 'K', 'L', 'V', '9', '0']) {
      assert.equal(runKey(note, command(note, keys)!, context), null);
    }
  });
});

test('every shortcut of creator/docs/features/shortcuts.md is in the map', () => {
  const docs = readFileSync(new URL('../../../creator/docs/features/shortcuts.md', import.meta.url), 'utf8');
  const arrow: Record<string, string> = { '←': 'ArrowLeft', '→': 'ArrowRight', '↑': 'ArrowUp', '↓': 'ArrowDown' };
  const all = new Set(KEY_MAP.flatMap(b => b.keys));
  const documented = [...docs.matchAll(/\*\*([^*]+?)\*\*(?= \||;)/g)].map(m => m[1]!)
    .filter(keys => !/click|drag/i.test(keys))
    .flatMap(keys => {
      const parts = keys.replace('Ctrl/Cmd', 'Mod').replace('Option', 'Alt').split('+');
      const last = parts.pop()!;
      const keysAtEnd = last === '/' ? [last] : last.split(/ ?\/ ?/);
      const modifiers = ['Mod', 'Alt', 'Shift'].filter(m => parts.includes(m)).map(m => `${m}+`).join('');
      return keysAtEnd.map(key => `${modifiers}${arrow[key] ?? key}`);
    });
  assert.ok(documented.length > 35);
  assert.deepEqual(documented.filter(keys => !all.has(keys)), []);
});
