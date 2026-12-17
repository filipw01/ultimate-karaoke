import assert from 'node:assert/strict';
import { test } from 'node:test';
import { addFlag, scrollRange, setDoubts, setEnd, setLoop, setSong, setStart } from '@uk/editor-model';
import { barBeat, barHandle, barMarks, barPlace, middleBeat, scrollToBar, zoomTo } from '../src/index.ts';
import { open, stageOf } from './helpers.ts';

// The bar goes from beat -22 to 378
const song = open([': 18 4 60 a_', ': 23 5 60 b_', '- 58', ': 178 20 60 c_', ': 188 20 60 d_'], {
  audio_duration: 19.9, cleanup_segments: [{ start_ms: 3900, end_ms: 4900 }],
});
const range = scrollRange(song);
const { view } = stageOf(song);

test('the handle is the middle of the view: zooming doesn\'t move it', () => {
  assert.deepEqual([range, barHandle(view, range)], [{ from: -22, to: 378 }, 0.18]);
  for (const zoom of [8, 30, 100]) assert.equal(barHandle(zoomTo(view, zoom, range), range), 0.18);
});

test('a press on the bar brings that place to the middle, as far as the song goes', () => {
  assert.equal(middleBeat(scrollToBar(view, 0.5, range)), 178);
  assert.deepEqual([0, 1].map(place => middleBeat(scrollToBar(view, place, range))), [28, 328]);
  assert.deepEqual([barPlace(178, range), barBeat(0.5, range), barBeat(7, range)], [0.5, 178, 378]);
});

test('what is marked on it', () => {
  const marks = barMarks(addFlag(setLoop(setEnd(setStart(song, 0.9), 14900), 78, 98), 138));
  assert.deepEqual(marks, {
    lanes: [{ singer: null, stretches: [{ from: 0.1, to: 0.125 }, { from: 0.5, to: 0.575 }] }],
    breaks: [{ at: 0.2, singer: null }],
    cleanup: [{ from: 0.2, to: 0.25, recorded: false }],
    loop: { from: 0.25, to: 0.3 }, flags: [0.4], problems: [0.525], doubts: [],
    gap: 0.055, start: 0.05, end: 0.75,
  });
});

test('where the engine wasn\'t sure, but not what is about the whole song', () => {
  const draft = setSong(song, { draft: true });
  const { doubts } = barMarks(setDoubts(draft, [{ kind: 'unsung', startMs: 11_900, endMs: 13_900 }, { kind: 'lyrics', artist: 'a', title: 'b' }]));
  assert.deepEqual(doubts, [{ from: 0.6, to: 0.7 }]);
});

test('a duet has a lane for each singer, and only the active one\'s line breaks', () => {
  const duet = open(['P1', ': 0 4 60 a_', '- 10', ': 20 4 60 c_', 'P2', ': 5 4 60 b_', '- 12', ': 30 4 60 d_']);
  const { lanes, breaks } = barMarks(duet);
  assert.deepEqual(lanes.map(lane => [lane.singer, lane.stretches.length]), [[1, 2], [2, 2]]);
  assert.deepEqual(breaks.map(b => b.singer), [1]);
});
