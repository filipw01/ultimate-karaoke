import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import {
  addCleanup, addFlag, clearLoop, markRange, rangeBeats, scrollRange, setBpm, deleteFlag, deleteNotes, findNotes, loopMs, loopRange, moveFlag, moveLoopEdge, nextMatch,
  nextPlace, nextProblem, nudgeFlag, setEnd, setLoop, setSessionNotes, setStart, toggleLoop, unsaved,
} from '../src/index.ts';
import { open, select, selected, steps } from './helpers.ts';

const solo = open([': 0 4 60 Hello_', '- 6', ': 10 4 62 world_']);

describe('flags', () => {
  test('a new one is selected, on a grid line; not undone, not saved by the engine', () => {
    const state = addFlag(select(solo, 0), 7.4);
    assert.deepEqual([state.flags, selected(state)], [[{ id: 3, beat: 7, timeMs: 1350 }], 'flag']);
    assert.deepEqual([steps(state), unsaved(state)], [0, { chart: false, local: true }]);
    assert.equal(addFlag(solo, 7, 4).flags[0]?.beat, 8);
  });

  test('moved by mouse and arrows, inside the song', () => {
    const flagged = addFlag(open([], { audio_duration: 3 }), 7);
    const id = flagged.flags[0]!.id;
    assert.deepEqual(moveFlag(flagged, id, 99).flags[0], { id, beat: 40, timeMs: 3000 });
    assert.deepEqual(moveFlag(flagged, id, -99).flags[0], { id, beat: -20, timeMs: 0 });
    assert.deepEqual([1, 4].flatMap(step => [nudgeFlag(flagged, id, 1, step), nudgeFlag(flagged, id, -1, step)]).map(s => s.flags[0]?.beat), [8, 6, 12, 4]);
    assert.equal(moveFlag(flagged, id, 7), flagged);
    assert.equal(nudgeFlag(flagged, 99, 1), flagged);
  });

  test('deleted', () => {
    const state = addFlag(addFlag(solo, 1), 2);
    const [first, second] = state.flags;
    assert.deepEqual([deleteFlag(state, first!.id).flags, selected(deleteFlag(state, first!.id))], [[second], 'flag']);
    assert.equal(selected(deleteFlag(state, second!.id)), 'none');
    assert.equal(deleteFlag(state, 99), state);
  });
});

test('session notes', () => {
  const state = setSessionNotes(solo, 'check the chorus');
  assert.deepEqual([state.sessionNotes, unsaved(state).local, setSessionNotes(state, 'check the chorus') === state], ['check the chorus', true, true]);
});

describe('the loop', () => {
  const view = { from: 0, to: 100 };

  test('L: a quarter note at the playhead, else in the middle of the view; again: off', () => {
    assert.deepEqual(toggleLoop(solo, 12.7, view).loop, { startBeat: 12, endBeat: 20 });
    assert.deepEqual(toggleLoop(solo, 200, view).loop, { startBeat: 50, endBeat: 58 });
    assert.equal(toggleLoop(toggleLoop(solo, 12, view), 50, view).loop, null);
  });

  test('on the marked range, which stays when the loop is off', () => {
    const marked = markRange(markRange(solo, 'in', 20.3), 'out', 60);
    const looped = toggleLoop(marked, 0, view);
    assert.deepEqual([marked.loop, marked.range, looped.loop], [null, { inBeat: 20, outBeat: 60 }, { startBeat: 20, endBeat: 60 }]);
    const off = toggleLoop(looped, 0, view);
    assert.deepEqual([off.loop, off.range], [null, marked.range]);
    assert.deepEqual([clearLoop(off).range, clearLoop(looped).loop, clearLoop(looped).range], [null, null, null]);
    assert.equal(unsaved(looped).chart || unsaved(looped).local, false);
  });

  test('I and O: an end that would come before the other one takes its place alone', () => {
    const marked = markRange(markRange(solo, 'in', 20), 'out', 60);
    assert.deepEqual(markRange(marked, 'in', 70).range, { inBeat: 70, outBeat: null });
    assert.deepEqual(markRange(marked, 'out', 20).range, { inBeat: null, outBeat: 20 });
    assert.deepEqual(rangeBeats(markRange(solo, 'out', 20))!.endBeat, 20);
    assert.ok(rangeBeats(markRange(solo, 'in', 20))!.endBeat >= scrollRange(solo).to - 1, 'to the end of the song');
    assert.equal(rangeBeats(solo), null);
  });

  test('I and O take a loop along', () => {
    const looped = setLoop(solo, 10, 40);
    assert.deepEqual([markRange(looped, 'in', 20).loop, markRange(looped, 'out', 30).loop], [{ startBeat: 20, endBeat: 40 }, { startBeat: 10, endBeat: 30 }]);
  });

  test('the marked range stays at its moment on another grid', () => {
    const faster = setBpm(markRange(markRange(solo, 'in', 20), 'out', 60), 600);
    assert.deepEqual(faster.range, { inBeat: 40, outBeat: 120 });
    assert.deepEqual(setBpm(markRange(solo, 'in', 20), 600).range, { inBeat: 40, outBeat: null });
  });

  test('an end of the range dragged without a loop', () => {
    const marked = markRange(solo, 'in', 20);
    assert.deepEqual(moveLoopEdge(marked, 'start', 30).range, { inBeat: 30, outBeat: null });
    assert.equal(moveLoopEdge(solo, 'start', 30), solo);
  });

  test('dragged on the ruler, in both directions, ten beats at least', () => {
    assert.deepEqual(setLoop(solo, 30.4, 9.6).loop, { startBeat: 10, endBeat: 30 });
    assert.deepEqual(setLoop(solo, 10, 12).loop, { startBeat: 10, endBeat: 20 });
  });

  test('its ends can\'t pass each other', () => {
    const state = setLoop(solo, 10, 40);
    assert.deepEqual(moveLoopEdge(state, 'start', 20.2).loop, { startBeat: 20, endBeat: 40 });
    assert.deepEqual(moveLoopEdge(state, 'start', 90).loop, { startBeat: 30, endBeat: 40 });
    assert.deepEqual(moveLoopEdge(state, 'end', 0).loop, { startBeat: 10, endBeat: 20 });
    assert.equal(moveLoopEdge(state, 'end', 40), state);
    assert.equal(moveLoopEdge(solo, 'end', 40), solo);
  });

  test('in ms, not before the song; and on a range', () => {
    assert.deepEqual(loopMs(setLoop(solo, -30, 10)), { startMs: 0, endMs: 1500 });
    assert.equal(loopMs(solo), null);
    assert.deepEqual(loopMs(loopRange(solo, { startMs: 1010, endMs: 1333 })), { startMs: 1010, endMs: 1333 });
    assert.equal(clearLoop(solo), solo);
  });
});

describe('places', () => {
  const song = addFlag(setLoop(setEnd(setStart(addCleanup(solo, 1250), 0.5), 3000), 20, 35), 8);

  test('with , and .', () => {
    const visited: number[] = [];
    for (let beat = -99; beat !== visited.at(-1); beat = nextPlace(song, 1, beat)) visited.push(beat);
    assert.deepEqual(visited.slice(1), [-20, -10, 0, 20, 40]);
    assert.equal(nextPlace(song, -1, 20), 0);
    assert.equal(nextPlace(song, -1, -20), -20, 'nothing before the first one');
  });

  test('with Shift also line breaks, flags and cleanup ranges', () => {
    assert.deepEqual([nextPlace(song, 1, 0, true), nextPlace(song, 1, 5, true), nextPlace(song, 1, 6, true)], [5, 6, 8]);
  });

  test('the place the playhead is at doesn\'t hold it', () => {
    assert.deepEqual([nextPlace(song, 1, -0.04), nextPlace(song, -1, 0.04)], [20, -10]);
  });
});

describe('the next problem', () => {
  const wrong = open([': 0 4 60 a', ': 2 4 60 b', ': 10 4 60 c', ': 12 4 60 d', ': 20 4 60 e', '- 22']);

  test('one after the other, round and round, the note selected', () => {
    let state = wrong;
    const seen = [];
    for (let i = 0; i < 4; i++) {
      state = nextProblem(state);
      assert.ok(state.notice?.code === 'problem');
      seen.push([state.notice.index, state.notice.total, state.notice.problem.kind, selected(state)]);
    }
    assert.deepEqual(seen.map(([index]) => index), [1, 2, 3, 1]);
    assert.deepEqual(seen[0]!.slice(1, 3), [3, 'overlap']);
    assert.equal(steps(state), 0);
  });

  test('after one is solved, the next one isn\'t skipped', () => {
    const first = nextProblem(wrong);
    const next = nextProblem(deleteNotes(select(first, 0)));
    assert.ok(next.notice?.code === 'problem');
    assert.deepEqual([next.notice.index, next.notice.total, next.notice.problem.beat >= 10], [1, 2, true]);
  });

  test('no problems: nothing', () => {
    assert.equal(nextProblem(solo), solo);
  });

  test('the other singer\'s note is told, not selected', () => {
    const duet = open(['P1', ': 0 4 60 a', 'P2', ': 10 4 72 b', ': 12 4 72 c']);
    const state = nextProblem(duet);
    assert.ok(state.notice?.code === 'problem');
    assert.deepEqual([state.notice.singer, selected(state)], [2, 'none']);
  });
});

describe('find', () => {
  test('syllables that contain the text, the case doesn\'t matter', () => {
    const found = (query: string) => findNotes(solo, query).map(n => n.id);
    assert.deepEqual([found('LO'), found(' world '), found('l'), found('x'), found('  ')], [[0], [2], [0, 2], [], []]);
  });

  test('in a duet only the active singer\'s', () => {
    const duet = open(['P1', ': 0 4 60 love', 'P2', ': 10 4 72 love']);
    assert.equal(findNotes({ ...duet, activeSinger: 2 }, 'love')[0]?.startBeat, 10);
  });

  test('the next and previous match, round and round', () => {
    assert.deepEqual([nextMatch(0, 1, 3), nextMatch(2, 1, 3), nextMatch(0, -1, 3), nextMatch(0, 1, 0)], [1, 0, 2, 0]);
  });
});
