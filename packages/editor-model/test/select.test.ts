import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import {
  clearSelection, extendSelection, pressEmpty, pressNote, selectAll, selectAtPlayhead, selectBox, selectCleanup,
  selectFlag, selectNext, selectNote, selectSinger, setActiveSinger, toggleNote,
} from '../src/index.ts';
import { open, primary, select, selected, steps } from './helpers.ts';

const solo = open([': 0 4 60 a', ': 4 4 62 b', '- 9', ': 10 4 64 c', ': 14 2 70 d_']);
const duet = open(['P1', ': 0 4 60 a', ': 10 4 60 both', 'P2', ': 5 4 72 b', ': 10 4 60 both']); // 0: singer 1, 1: both, 2: singer 2

describe('clicking', () => {
  test('a click selects only that note, or a line break', () => {
    assert.deepEqual(selected(selectNote(select(solo, 0, 1), 3)), [3]);
    assert.deepEqual(selected(selectNote(solo, 2)), [2]);
  });

  test('the button going down on a group keeps it, with the note clicked as the one to act on', () => {
    const state = pressNote(select(solo, 0, 1), 0);
    assert.deepEqual([selected(state), primary(state)], [[0, 1], 0]);
    assert.deepEqual(selected(pressNote(select(solo, 0, 1), 3)), [3]);
  });

  test('the menu on an empty place drops one note, but keeps a group', () => {
    assert.equal(selected(pressEmpty(select(solo, 0))), 'none');
    assert.deepEqual(selected(pressEmpty(select(solo, 0, 1))), [0, 1]);
  });

  test('Ctrl+click puts a note in and takes it out', () => {
    const two = toggleNote(select(solo, 0), 1);
    assert.deepEqual([selected(two), primary(two)], [[0, 1], 1]);
    // The note to act on is still a selected one: Delete did nothing after this
    const one = toggleNote(two, 1);
    assert.deepEqual([selected(one), primary(one)], [[0], 0]);
    assert.equal(selected(toggleNote(one, 0)), 'none');
  });

  test('a line break is selected alone', () => {
    assert.deepEqual(selected(toggleNote(select(solo, 0), 2)), [2]);
  });

  test('one kind at a time', () => {
    assert.equal(selected(selectFlag(select(solo, 0), 7)), 'flag');
    assert.equal(selected(selectCleanup(select(solo, 0), 7)), 'cleanup');
    assert.deepEqual(selected(selectNote(selectFlag(solo, 7), 0)), [0]);
    assert.equal(clearSelection(solo), solo);
  });

  test('selecting is no undo step and nothing to save', () => {
    const state = selectNote(solo, 0);
    assert.deepEqual([steps(state), state.revision], [0, 0]);
  });
});

describe('rubber band', () => {
  test('takes what it touches, in any direction, and adds it to the selection', () => {
    const box = { fromBeat: 12, toBeat: 3, fromPitch: 66, toPitch: 61.6 };
    assert.deepEqual(selected(selectBox(solo, box)), [1, 3]);
    assert.deepEqual(selected(selectBox(select(solo, 4), box)), [1, 3, 4]);
  });

  test('touching nothing keeps the selection', () => {
    const state = select(solo, 0);
    assert.equal(selectBox(state, { fromBeat: 20, toBeat: 30, fromPitch: 50, toPitch: 80 }), state);
  });

  test('a note reaches half a pitch up and down', () => {
    const at = (pitch: number) => selected(selectBox(solo, { fromBeat: 0, toBeat: 1, fromPitch: pitch, toPitch: pitch + 0.1 }));
    assert.deepEqual([at(60.4), at(60.6)], [[0], 'none']);
  });

  test('in a duet only what the active singer sings', () => {
    assert.deepEqual(selected(selectBox(duet, { fromBeat: 0, toBeat: 20, fromPitch: 50, toPitch: 80 })), [0, 1]);
  });
});

describe('all, next, extend', () => {
  test('all notes, without line breaks', () => {
    assert.deepEqual(selected(selectAll(solo)), [0, 1, 3, 4]);
  });

  test('in a duet the user says whose', () => {
    const whose = (active: boolean, other: boolean, linked: boolean) => selected(selectAll(duet, { active, other, linked }));
    assert.deepEqual([whose(true, false, false), whose(false, true, false), whose(false, false, true), whose(true, true, true)],
      [[0], [2], [1], [0, 1, 2]]);
    assert.equal(whose(false, false, false), 'none');
    assert.deepEqual(selected(selectSinger(duet, 2)), [1, 2]);
  });

  test('Tab goes along the notes, not over line breaks, and stops at the ends', () => {
    assert.deepEqual(selected(selectNext(select(solo, 1), 1)), [3]);
    assert.deepEqual(selected(selectNext(select(solo, 3), -1)), [1]);
    const last = select(solo, 4);
    assert.equal(selectNext(last, 1), last);
    const group = select(solo, 0, 1);
    assert.equal(selectNext(group, 1), group);
    assert.deepEqual(selected(selectNext(select(duet, 0), 1)), [1], 'over the other singer\'s note');
  });

  test('Alt+arrow adds the note that touches, again and again', () => {
    const two = extendSelection(select(solo, 0), 1);
    assert.deepEqual([selected(two), primary(two)], [[0, 1], 1]);
    assert.equal(extendSelection(two, 1), two, 'the next one starts two beats later');
    const touching = open([': 0 2 60 a', ': 2 2 60 b', ': 4 2 60 c', ': 6 2 60 d']);
    const three = extendSelection(extendSelection(select(touching, 1), 1), -1);
    assert.deepEqual(selected(three), [0, 1, 2]);
  });

  test('Y: the note at the playhead, else the one starting nearest', () => {
    const at = (beat: number) => selected(selectAtPlayhead(solo, beat));
    assert.deepEqual([at(5.5), at(4), at(8.5), at(100), at(-5)], [[1], [1], [3], [4], [0]]);
    assert.deepEqual(selected(selectAtPlayhead(duet, 6)), [1], 'not the other singer\'s');
    const empty = open([]);
    assert.equal(selectAtPlayhead(empty, 0), empty);
  });
});

test('another singer: their notes and the linked ones stay selected', () => {
  const state = setActiveSinger(select(duet, 0, 1), 2);
  assert.deepEqual([state.activeSinger, selected(state), primary(state)], [2, [1], 1]);
  assert.equal(setActiveSinger(duet, 1), duet);
});
