import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { addFlag, cancelPaste, copy, cut, paste, pasteBeat, selectNote, undo } from '../src/index.ts';
import { open, select, selected, show, steps } from './helpers.ts';

const solo = open([': 10 4 60 a', 'F 14 2 62 b_', '- 17', '* 20 4 64 c']);

describe('copy and paste', () => {
  test('again and again, the first note at the beat, with the types', () => {
    const once = paste(copy(select(solo, 1, 0)), 30.4);
    assert.deepEqual(show(once).slice(4), [': 30 4 60 a', 'F 34 2 62 b_']);
    assert.deepEqual([selected(once), steps(once)], [[4, 5], 1]);
    const twice = paste(once, 0);
    assert.deepEqual(show(twice).slice(0, 2), [': 0 4 60 a', 'F 4 2 62 b_']);
    assert.deepEqual(selected(twice), [6, 7]);
    assert.equal(cancelPaste(twice).clipboard, null);
  });

  test('copying takes notes only, and needs some', () => {
    assert.equal(copy(solo), solo);
    const line = select(solo, 2);
    assert.equal(copy(line), line);
    assert.equal(paste(solo, 0), solo);
  });
});

describe('cut and paste', () => {
  test('the notes stay until they are placed, once', () => {
    const taken = cut(select(solo, 0, 3));
    assert.deepEqual([show(taken), steps(taken), [...taken.clipboard!.cutIds]], [show(solo), 0, [0, 3]]);
    const placed = paste(taken, 40);
    assert.deepEqual(show(placed), ['F 14 2 62 b_', '- 17', ': 40 4 60 a', '* 50 4 64 c']);
    assert.deepEqual([placed.clipboard, selected(placed), steps(placed)], [null, [4, 5], 1]);
    assert.deepEqual(show(undo(placed)), show(solo));
  });

  test('cancelled, nothing has changed', () => {
    const state = cancelPaste(cut(select(solo, 0)));
    assert.deepEqual([show(state), state.revision, state.clipboard], [show(solo), 0, null]);
    assert.equal(cancelPaste(solo), solo);
  });

  test('a note changed or deleted meanwhile: the notes as they were cut are placed', () => {
    const state = paste(undo(cut(select(solo, 0))), 40);
    assert.equal(show(state).at(-1), ': 40 4 60 a');
  });
});

test('in a duet the pasted notes are the active singer\'s', () => {
  const duet = { ...open(['P1', ': 0 4 60 a', 'P2', ': 6 4 72 b']), activeSinger: 2 as const };
  assert.equal(show(paste(copy(select(duet, 0)), 20)).at(-1), ': 20 4 60 a /2');
});

test('Ctrl+V pastes under the mouse, else at the selected flag, else at the playhead', () => {
  const flagged = addFlag(solo, 50);
  assert.deepEqual([pasteBeat(flagged, 7.6, 3), pasteBeat(flagged, null, 3), pasteBeat(selectNote(flagged, 0), null, 3.4)], [8, 50, 3]);
});
