import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import type { Doubt } from '@uk/engine-client/doubt';
import {
  deleteNotes, dismissDoubts, doubtKey, insertBreak, insertNote, moveNotes, nextProblem, openDoubts, setBpm, setDoubts, setSong,
} from '../src/index.ts';
import type { EditorState } from '../src/index.ts';
import { open, select, selected, steps } from './helpers.ts';

// One beat every 50 ms, beat 0 at 1000 ms. Lines from 1000, 2000 and 5000 ms
const draft = open([': 0 4 60 One_', ': 5 4 60 more_', '- 12', ': 20 4 62 A_', ': 25 2 62 long_', ': 28 2 62 ~', ': 32 4 62 line_', '- 40', ': 80 4 64 end_'], {
  headers: ['#TAGS:Draft'],
});
const UNSURE: Doubt = { kind: 'unsure', line: 1, startMs: 1020 };
const LONG: Doubt = { kind: 'long', line: 2, startMs: 2000, syllables: 3 };
const UNSUNG: Doubt = { kind: 'unsung', startMs: 3200, endMs: 4800 };
const TEMPO: Doubt = { kind: 'tempo', bpm: 300 };
const LYRICS: Doubt = { kind: 'lyrics', artist: 'Other', title: 'Song' };
const withDoubts = (...doubts: Doubt[]) => setDoubts(draft, doubts);
const places = (state: EditorState) => openDoubts(state).map(({ kind, beat, endBeat, ids }) => [kind, Math.round(beat), endBeat && Math.round(endBeat), ids.length]);

describe('where the engine wasn\'t sure', () => {
  test('a line has its notes, singing without notes its stretch, what is about the song comes first', () => {
    assert.deepEqual(places(withDoubts(UNSURE, UNSUNG, LONG, TEMPO, LYRICS)), [
      ['tempo', 0, null, 0], ['lyrics', 0, null, 0], ['unsure', 0, 9, 2], ['long', 20, 36, 4], ['unsung', 44, 76, 0],
    ]);
  });

  test('only while it is a draft', () => {
    const state = withDoubts(UNSURE, LYRICS);
    assert.deepEqual(openDoubts(setSong(state, { draft: false })), []);
    assert.equal(openDoubts(setSong(state, { draft: true })).length, 2);
  });

  test('what was acted on is gone: a divided line, notes for the singing, another tempo', () => {
    const state = withDoubts(LONG, UNSUNG, TEMPO);
    const kinds = (s: EditorState) => openDoubts(s).map(d => d.kind);
    assert.deepEqual(kinds(insertBreak(state, 31)), ['tempo', 'unsung']);
    assert.deepEqual(kinds(insertNote(state, { beat: 50, pitch: 60 })), ['tempo', 'long']);
    assert.deepEqual(kinds(setBpm(state, 150)), ['long', 'unsung']);
  });

  test('it stays at its moment of the song when the notes are moved or deleted', () => {
    const state = withDoubts(UNSURE);
    assert.deepEqual(places(deleteNotes(select(state, 0, 1))), [['unsure', 0, 0, 0]]);
    assert.deepEqual(places(moveNotes(select(state, 0, 1), { beats: 2 })), [['unsure', 2, 11, 2]]);
    assert.deepEqual(places(moveNotes(select(state, 0, 1), { beats: 10 })), [['unsure', 0, 0, 0]]);
  });
});

describe('on the way through the problems', () => {
  const wrong = setDoubts(insertNote(draft, { beat: 22, pitch: 60 }), [UNSURE, UNSUNG, LYRICS]);

  test('in song order with what is wrong in the chart; only a line has a note to select', () => {
    let state = wrong;
    const seen = [];
    for (let i = 0; i < 5; i++) {
      state = nextProblem(state);
      assert.ok(state.notice?.code === 'problem');
      const { index, total, problem, singer } = state.notice;
      seen.push([index, total, problem.kind, typeof selected(state) === 'string' ? selected(state) : 'a note', singer]);
    }
    assert.deepEqual(seen.map(([index]) => index), [1, 2, 3, 4, 5]);
    assert.deepEqual(seen.map(s => s[2]).sort(), ['lyrics', 'overlap', 'overlap', 'unsung', 'unsure']);
    assert.deepEqual(seen.find(s => s[2] === 'unsung'), [5, 5, 'unsung', 'none', undefined]);
    assert.deepEqual(seen.find(s => s[2] === 'unsure')?.[3], 'a note');
  });

  test('dismissed: the one, then all; it is no edit', () => {
    const one = dismissDoubts(wrong, { ...UNSURE });
    assert.deepEqual(one.doubts.map(d => d.kind), ['unsung', 'lyrics']);
    assert.deepEqual([dismissDoubts(one).doubts.length, dismissDoubts(one, UNSURE) === one], [0, true]);
    assert.deepEqual([one.revision, steps(one)], [wrong.revision, steps(wrong)]);
  });

  test('after the one shown is dismissed the next isn\'t skipped', () => {
    const state = setDoubts(draft, [UNSURE, LONG, UNSUNG]);
    const next = nextProblem(dismissDoubts(nextProblem(state), UNSURE));
    assert.ok(next.notice?.code === 'problem');
    assert.deepEqual([next.notice.index, next.notice.total, next.notice.problem.kind], [1, 2, 'long']);
  });
});

test('each is known again by what it is about', () => {
  assert.deepEqual([UNSURE, LONG, UNSUNG, TEMPO, LYRICS].map(doubtKey), ['unsure 1020', 'long 2000', 'unsung 3200', 'tempo 300', 'lyrics Other - Song']);
});
