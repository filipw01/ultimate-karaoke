import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import {
  addCleanup, audioEdits, deleteCleanup, joinCleanup, joinable, lostRecordings, moveCleanup, nudgeCleanup, readCleanup, selectCleanup,
  setLoop, setRecorded, splitCleanup, undo,
} from '../src/index.ts';
import type { EditorState } from '../src/index.ts';
import { notice, open, selected, steps } from './helpers.ts';

type Stored = [from: number, to: number, recorded?: boolean];
const withRanges = (...ranges: Stored[]) => open([], {
  audio_duration: 10, cleanup_segments: ranges.map(([start_ms, end_ms, patched = false]) => ({ start_ms, end_ms, patched })),
});
const ranges = (state: EditorState): Stored[] => state.chart.cleanup.map(r => (r.recorded ? [r.startMs, r.endMs, true] : [r.startMs, r.endMs]));

describe('adding', () => {
  test('half a second or a beat, selected, one undo step', () => {
    const state = addCleanup(withRanges([4000, 5000]), 1000);
    assert.deepEqual([ranges(state), selected(state), steps(state)], [[[1000, 1500], [4000, 5000]], 'cleanup', 1]);
    assert.deepEqual(ranges(addCleanup(open([], { bpm: 20 }), 1000)), [[1000, 1750]]);
  });

  test('inside the loop: the loop', () => {
    assert.deepEqual(ranges(addCleanup(setLoop(withRanges(), 0, 20), 1300)), [[1000, 2000]]);
    assert.deepEqual(ranges(addCleanup(setLoop(withRanges(), 0, 20), 2300)), [[2300, 2800]]);
  });

  test('not over another one', () => {
    const state = addCleanup(withRanges([1400, 2000]), 1000);
    assert.deepEqual([notice(state), steps(state), ranges(state)], ['cleanupOverlap', 0, [[1400, 2000]]]);
    assert.equal(ranges(addCleanup(withRanges([1500, 2000]), 1000)).length, 2, 'touching is fine');
  });
});

describe('moving', () => {
  const song = withRanges([0, 500], [1000, 2000], [3000, 4000]);
  const middle = song.chart.cleanup[1]!.id;
  const moved = (what: 'range' | 'start' | 'end', by: number) => ranges(moveCleanup(song, middle, what, by))[1];

  test('between its neighbours, 10 ms away from them', () => {
    assert.deepEqual([moved('range', 100), moved('range', 5000), moved('range', -5000)], [[1100, 2100], [1990, 2990], [510, 1510]]);
    assert.deepEqual([moved('start', -5000), moved('end', 5000)], [[510, 2000], [1000, 2990]]);
  });

  test('50 ms long at least', () => {
    assert.deepEqual([moved('start', 5000), moved('end', -5000)], [[1950, 2000], [1000, 1050]]);
  });

  test('inside the song', () => {
    const last = song.chart.cleanup[2]!.id;
    assert.deepEqual(ranges(moveCleanup(song, last, 'range', 9000))[2], [9000, 10000]);
    assert.deepEqual(ranges(moveCleanup(song, last, 'end', 9000))[2], [3000, 10000]);
  });

  test('touching its neighbour it stays', () => {
    const touching = withRanges([0, 500], [500, 600]);
    const id = touching.chart.cleanup[1]!.id;
    assert.equal(moveCleanup(touching, id, 'range', -20), touching);
    assert.equal(moveCleanup(touching, id, 'start', -20), touching);
  });

  test('not a recorded one', () => {
    const recorded = withRanges([1000, 2000, true]);
    assert.equal(moveCleanup(recorded, recorded.chart.cleanup[0]!.id, 'range', 100), recorded);
  });

  test('with the arrows by beats', () => {
    assert.deepEqual(ranges(nudgeCleanup(selectCleanup(song, middle), 'end', -4))[1], [1000, 1800]);
    assert.equal(nudgeCleanup(song, 'end', -4), song);
  });
});

describe('splitting and joining', () => {
  test('both parts stay what they were; the right one is selected', () => {
    for (const recorded of [false, true]) {
      const song = withRanges([1000, 2000, recorded]);
      const state = splitCleanup(song, song.chart.cleanup[0]!.id, 1400);
      const right = state.chart.cleanup[1]!;
      assert.deepEqual([right.startMs, right.endMs, right.recorded, state.selection], [1400, 2000, recorded, { kind: 'cleanup', id: right.id }]);
      assert.deepEqual(ranges(joinCleanup(state, state.chart.cleanup[0]!.id)), ranges(song));
    }
  });

  test('not within 50 ms of an end', () => {
    const song = withRanges([1000, 2000]);
    for (const at of [1050, 1950, 3000]) assert.equal(notice(splitCleanup(song, song.chart.cleanup[0]!.id, at)), 'cleanupEdge');
  });

  test('joined up to 150 ms apart, recorded ones only with recorded ones', () => {
    const song = withRanges([0, 1000], [1150, 2000], [2151, 3000], [3000, 4000, true]);
    const [a, b, c] = song.chart.cleanup.map(r => r.id) as [number, number, number];
    assert.deepEqual(ranges(joinCleanup(song, a))[0], [0, 2000]);
    assert.deepEqual([b, c, 99].map(id => notice(joinCleanup(song, id))), ['cleanupTooFar', 'cleanupMixed', null]);
    assert.deepEqual([joinable(song, { id: b }), joinable(song, { ms: 1100 }), joinable(song, { ms: 2100 }), joinable(song, { id: c })]
      .map(list => list.map(r => r.id)), [[a], [a], [], []]);
  });
});

test('deleting, emptying, recording', () => {
  const song = withRanges([1000, 2000, true]);
  const { id } = song.chart.cleanup[0]!;
  assert.deepEqual([ranges(deleteCleanup(song, id)), selected(deleteCleanup(selectCleanup(song, id), id))], [[], 'none']);
  assert.equal(deleteCleanup(song, 99), song);
  assert.deepEqual(ranges(setRecorded(song, id, false)), [[1000, 2000]]);
  assert.deepEqual(ranges(undo(setRecorded(song, id, false))), [[1000, 2000, true]]);
  assert.equal(setRecorded(song, id, true), song);
});

describe('the edits of the vocals', () => {
  const edits = (before: Stored[], after: Stored[], hasEdited = true) =>
    audioEdits(withRanges(...before).chart.cleanup, withRanges(...after).chart.cleanup, hasEdited)
      .map(e => ('start_ms' in e ? `${e.op} ${e.start_ms}-${e.end_ms}` : e.op));

  test('the first range makes the edited vocals, the last one removes them', () => {
    assert.deepEqual(edits([], [[1000, 1500]], false), ['create', 'mute 1000-1500']);
    assert.deepEqual(edits([[1000, 1500]], []), ['delete']);
    assert.deepEqual(edits([], [], false), []);
  });

  test('a move mutes and restores only what differs', () => {
    assert.deepEqual(edits([[1000, 2000]], [[1200, 2200]]), ['restore 1000-1200', 'mute 2000-2200']);
    assert.deepEqual(edits([[1000, 2000]], [[3000, 4000]]), ['restore 1000-2000', 'mute 3000-4000']);
  });

  test('a split needs none, a join mutes what was between', () => {
    assert.deepEqual(edits([[1000, 2000]], [[1000, 1400], [1400, 2000]]), []);
    assert.deepEqual(edits([[1000, 1400], [1500, 2000]], [[1000, 2000]]), ['mute 1400-1500']);
  });

  test('a recorded range: emptied or deleted', () => {
    assert.deepEqual(edits([[1000, 2000, true]], [[1000, 2000]]), ['mute 1000-2000']);
    assert.deepEqual(edits([[1000, 2000, true], [3000, 4000]], [[3000, 4000]]), ['restore 1000-2000']);
    assert.deepEqual(edits([[1000, 2000]], [[1000, 2000, true]]), [], 'the recording itself writes it');
  });

  test('ranges from before there were edited vocals are muted too', () => {
    assert.deepEqual(edits([[1000, 2000]], [[1000, 2000], [3000, 4000]], false), ['create', 'mute 1000-2000', 'mute 3000-4000']);
  });
});

test('recordings that are gone: deleted, emptied, not split or joined', () => {
  const lost = (before: Stored[], after: Stored[]) =>
    lostRecordings(withRanges(...before).chart.cleanup, withRanges(...after).chart.cleanup).map(r => [r.start_ms, r.end_ms]);
  assert.deepEqual(lost([[1000, 2000, true], [3000, 4000]], []), [[1000, 2000]]);
  assert.deepEqual(lost([[1000, 2000, true]], [[1000, 2000]]), [[1000, 2000]]);
  assert.deepEqual(lost([[1000, 2000, true]], [[1000, 1400, true], [1400, 2000, true]]), []);
  assert.deepEqual(lost([[1000, 2000, true]], [[1000, 1400, true], [1400, 2000]]), [[1400, 2000]]);
  assert.deepEqual(lost([[1000, 1400, true], [1400, 2000, true]], [[1000, 2000, true]]), []);
});

test('reading what the engine stored', () => {
  const read = (stored: Parameters<typeof readCleanup>[0], all = false) =>
    readCleanup(stored, { bpm: 300, gapMs: 1000 }, 5, all).map(({ id, startMs, endMs, recorded }) => [id, startMs, endMs, recorded]);
  assert.deepEqual(read([{ start_ms: 900, end_ms: 300 }, { start_ms: 0, end_ms: 10 }]), [[6, 0, 50, false], [5, 300, 900, false]]);
  assert.deepEqual(read([{ start_beat: 0, end_beat: 20 }, { start_ms: 1 }, {}]), [[5, 1000, 2000, false]], 'old sessions: beats');
  assert.deepEqual(read([{ start_ms: 0, end_ms: 100 }], true), [[5, 0, 100, true]]);
  assert.deepEqual(read([{ start_ms: 0, end_ms: 100, patched: false }], true), [[5, 0, 100, false]]);
});
