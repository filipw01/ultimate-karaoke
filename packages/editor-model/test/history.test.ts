import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  MAX_UNDO, addCleanup, addFlag, deleteNotes, insertNote, moveNotes, pickDownbeat, redo, renameSingers, selectCleanup, setBpm,
  setGap, setStart, undo, unsaved,
} from '../src/index.ts';
import type { EditorState } from '../src/index.ts';
import { open, select, selected, show, steps } from './helpers.ts';

const song = open([': 0 4 60 a', ': 4 4 62 b_']);

test('undo and redo bring back notes, BPM, GAP, downbeat, headers and cleanup ranges', () => {
  const commands: ((state: EditorState) => EditorState)[] = [
    s => moveNotes(select(s, 0), { beats: -2 }), s => setBpm(s, 600), s => setGap(s, 4), s => pickDownbeat(s, 8),
    s => renameSingers(s, { p1: 'Ann', p2: 'Bo' }), s => addCleanup(s, 100),
  ];
  const states = [song];
  for (const command of commands) states.push(command(states.at(-1)!));
  let state = states.at(-1)!;
  for (const before of states.slice(0, -1).reverse()) {
    state = undo(state);
    assert.deepEqual(state.chart, before.chart);
  }
  assert.equal(undo(state), state);
  for (const after of states.slice(1)) {
    state = redo(state);
    assert.deepEqual(state.chart, after.chart);
  }
  assert.equal(redo(state), state);
});

test('at most 50 steps', () => {
  let state = song;
  for (let i = 0; i < MAX_UNDO + 5; i++) state = insertNote(state, { beat: 10 * i, pitch: 60 });
  assert.equal(steps(state), 50);
  for (let i = 0; i < MAX_UNDO; i++) state = undo(state);
  assert.equal(state.chart.notes.length, 2 + 5);
});

test('a new command ends redo', () => {
  const state = insertNote(undo(insertNote(song, { beat: 20, pitch: 60 })), { beat: 30, pitch: 60 });
  assert.equal(state.history.redo.length, 0);
  assert.equal(show(state).length, 3);
});

test('only what still exists stays selected', () => {
  assert.deepEqual(selected(undo(deleteNotes(select(song, 0)))), 'none');
  assert.deepEqual(selected(undo(moveNotes(select(song, 0, 1), { beats: 1 }))), [0, 1]);
  assert.deepEqual(selected(undo(insertNote(song, { beat: 20, pitch: 60 }))), 'none');
  const cleaned = addCleanup(song, 100);
  assert.equal(selected(undo(selectCleanup(cleaned, cleaned.chart.cleanup[0]!.id))), 'none');
});

test('flags and START aren\'t undone', () => {
  const state = undo(setStart(addFlag(moveNotes(select(song, 1), { beats: 1 }), 9), 0.5));
  assert.deepEqual([state.flags.length, state.startSec, show(state)], [1, 0.5, show(song)]);
});

test('an undone change has to be saved as well', () => {
  const moved = moveNotes(select(song, 0), { beats: 1 });
  assert.deepEqual([unsaved(song).chart, unsaved(moved).chart, unsaved(undo(moved)).chart], [false, true, true]);
});
