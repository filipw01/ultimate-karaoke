import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { isBreak, msOfBeat } from '@uk/chart';
import {
  addFlag, alignGrid, applyTappedBpm, beatsPerQuarter, bpmConcern, downbeatBeat, firstNoteSec, gridStep, metronomeIntervals,
  moveNotes, multipliedBpm, pick, pickDownbeat, redo, resetDownbeat, setBpm, setEnd, setGap, setLoop, setMetronome,
  setStart, snapTo, startPastFirstNote, tap, tappedBpm, toggleAlign, togglePick, undo,
} from '../src/index.ts';
import type { EditorState } from '../src/index.ts';
import { notice, open, select, selected, show, steps, timings } from './helpers.ts';

const lines = [': 0 4 60 a', ': 4 4 62 b_', '- 9', ': 12 4 64 c'];
const plain = open(lines);
/** As from the engine: with a timing per note. */
const timed = open(lines, { syllable_timings: timings(plain) });
const moments = ({ chart }: EditorState) => chart.notes.map(n => msOfBeat(n.startBeat, chart));

test('the grid on the screen', () => {
  assert.deepEqual([60, 100, 240, 300, 480, 0].map(beatsPerQuarter), [2, 4, 8, 8, 16, 8]);
  assert.deepEqual([gridStep(300, 4), gridStep(300, 3.9), gridStep(60, 1)], [1, 4, 1]);
  assert.deepEqual([snapTo(5, 4), snapTo(6, 4), snapTo(-1, 4)], [4, 8, 0]);
});

describe('BPM', () => {
  for (const [name, song] of [['with timings', timed], ['without timings', plain]] as const) {
    test(`${name}: everything stays at its moment`, () => {
      const state = setBpm(select(song, 1, 2), 600);
      assert.deepEqual(show(state), [': 0 8 60 a', ': 8 8 62 b_', '- 18', ': 24 8 64 c']);
      assert.deepEqual(moments(state), moments(song));
      assert.deepEqual([selected(state), steps(state), state.chart.bpm], [[1, 2], 1, 600], 'the same notes stay selected');
      assert.deepEqual(undo(state).chart, song.chart);
    });
  }

  test('there and back changes nothing', () => {
    assert.deepEqual(show(setBpm(setBpm(timed, 600), 300)), show(timed));
  });

  test('notes moved before are where they were moved to', () => {
    assert.deepEqual(show(setBpm(moveNotes(select(timed, 3), { beats: 8 }), 600)).at(-1), ': 40 8 64 c');
  });

  test('flags and the loop stay at their moments', () => {
    const state = setBpm(setLoop(addFlag(timed, 7), 10, 30), 450);
    assert.deepEqual(state.flags[0], { id: 4, beat: 11, timeMs: 1350 });
    assert.deepEqual(state.loop, { startBeat: 15, endBeat: 45 });
    assert.deepEqual(undo(state).flags[0]?.beat, 7);
  });

  test('without line breaks the timings\' lines make them, with ids of their own', () => {
    const notes = open([': 0 4 60 a', ': 20 4 60 b']);
    const song = open([': 0 4 60 a', ': 20 4 60 b'], { syllable_timings: timings(notes).map((t, i) => ({ ...t, line_index: i })) });
    const state = setBpm(song, 600);
    assert.deepEqual(state.chart.notes.map(n => [n.id, isBreak(n)]), [[0, false], [2, true], [1, false]]);
    assert.equal(state.nextId, 3);
  });

  test('a duet keeps its singers and overlaps', () => {
    const duet = ['P1', ': 0 4 60 a', 'P2', ': 2 4 72 b'];
    const song = open(duet, { syllable_timings: timings(open(duet)) });
    assert.deepEqual(show(setBpm(song, 600)), [': 0 8 60 a /1', ': 4 8 72 b /2']);
  });

  test('below 100 refused, below 200 to confirm', () => {
    assert.deepEqual([99.9, NaN, 100, 199, 200].map(bpmConcern), ['tooLow', 'tooLow', 'low', 'low', null]);
    const state = setBpm(plain, 75);
    assert.deepEqual([state.notice, state.chart === plain.chart], [{ code: 'bpmTooLow', bpm: 75 }, true]);
    assert.equal(setBpm(plain, 300), plain);
  });
});

describe('GAP', () => {
  for (const [name, song] of [['with timings', timed], ['without timings', plain]] as const) {
    test(`${name}: the beat becomes beat 0, and everything stays at its moment`, () => {
      const state = setGap(song, 4);
      assert.equal(state.chart.gapMs, 1200);
      assert.deepEqual(show(state), [': -4 4 60 a', ': 0 4 62 b_', '- 5', ': 8 4 64 c']);
      assert.deepEqual(moments(state), moments(song));
    });
  }

  test('whole ms; after the first note is fine, before the song not', () => {
    const song = open([': 0 4 60 a'], { bpm: 287 });
    assert.equal(setGap(song, 1).chart.gapMs, 1052);
    assert.equal(setGap(plain, 50).chart.gapMs, 3500);
    assert.equal(notice(setGap(plain, -21)), 'beforeSong');
    assert.equal(setGap(plain, -20).chart.gapMs, 0);
    assert.equal(setGap(plain, 0), plain);
  });

  test('the downbeat stays at its moment too', () => {
    const state = setGap(pickDownbeat(timed, 6), 4);
    assert.deepEqual([state.chart.metronome.anchorBeat, state.chart.downbeatOffsetMs], [2, 1300]);
  });
});

describe('the tapper', () => {
  test('one decimal, from the second tap on; a pause of over 3 s begins anew', () => {
    const taps = [0, 500, 1001, 1500].reduce(tap, [] as number[]);
    assert.deepEqual([tappedBpm([]), tappedBpm([7]), tappedBpm(taps), tappedBpm([0, 490])], [null, null, 120, 122.4]);
    assert.deepEqual([tap(taps, 4500).length, tap(taps, 4501)], [5, [4501]]);
  });

  test('applied with a multiplier', () => {
    assert.equal(multipliedBpm(122.4, 3), 367.2);
    assert.equal(applyTappedBpm(plain, 120, 4).chart.bpm, 480);
    assert.equal(notice(applyTappedBpm(plain, 90, 1)), 'bpmTooLow');
  });
});

describe('downbeat and metronome', () => {
  test('a picked beat starts the measures', () => {
    const state = pickDownbeat(plain, 6);
    assert.deepEqual([downbeatBeat(state.chart), state.chart.downbeatOffsetMs, steps(state)], [6, 1300, 1]);
    assert.equal(pickDownbeat(state, 6), state);
  });

  test('without one: #DOWNBEATOFFSET, else beat 0', () => {
    assert.equal(downbeatBeat(plain.chart), 0);
    assert.equal(downbeatBeat(open(lines, { headers: ['#DOWNBEATOFFSET:1210'] }).chart), 4);
  });

  test('time signature and speed', () => {
    assert.deepEqual(metronomeIntervals(plain.chart), { click: 8, measure: 32 });
    const waltz = setMetronome(pickDownbeat(plain, 0), { numerator: 6, denominator: 8, speed: 2 });
    assert.deepEqual(metronomeIntervals(waltz.chart), { click: 2, measure: 12 });
    assert.equal(setMetronome(waltz, { speed: 16 }).chart.metronome.speed, 8);
    assert.equal(setMetronome(waltz, { speed: 0.1 }).chart.metronome.speed, 0.25);
    assert.equal(setMetronome(waltz, { numerator: 6 }), waltz);
    assert.equal(setMetronome(waltz, { denominator: 0 }), waltz);
    assert.equal(setMetronome(plain, { speed: 2 }), plain, 'only with a downbeat');
  });

  test('reset', () => {
    const state = resetDownbeat(setMetronome(pickDownbeat(plain, 6), { speed: 2 }));
    assert.deepEqual([state.chart.metronome, state.chart.downbeatOffsetMs], [plain.chart.metronome, null]);
    assert.equal(resetDownbeat(plain), plain);
  });
});

describe('grid alignment', () => {
  test('the grid follows the dragged marker; notes move with it, flags don\'t', () => {
    const state = alignGrid(pickDownbeat(addFlag(plain, 7), 4), 0.4);
    assert.deepEqual([state.chart.gapMs, state.chart.downbeatOffsetMs, state.chart.metronome.anchorBeat], [1020, 1220, 4]);
    assert.deepEqual([show(state), state.flags[0]], [show(plain), { id: 4, beat: 7, timeMs: 1350 }]);
  });

  test('GAP moves half a beat at most', () => {
    const gaps = [0.6, 3, 3.2, -0.5].map(beats => alignGrid(plain, beats).chart.gapMs);
    assert.deepEqual(gaps, [980, 1000, 1010, 1025]);
    assert.equal(alignGrid(plain, 3).chart.metronome.anchorBeat, 3);
  });

  test('never before the song\'s start; no distance is no change', () => {
    const early = open(lines, { gap_ms: 10 });
    assert.equal(alignGrid(early, -0.4).chart.gapMs, 40);
    assert.equal(alignGrid(plain, 0), plain);
  });

  test('its markers are shown until the same command again; a pick ends it, and it ends a pick', () => {
    const aligning = toggleAlign(togglePick(plain, 'gap'));
    assert.deepEqual([aligning.aligning, aligning.pickMode], [true, null]);
    assert.equal(alignGrid(aligning, 0.4).aligning, true);
    assert.equal(toggleAlign(aligning).aligning, false);
    assert.equal(togglePick(aligning, 'gap').aligning, false);
  });
});

describe('START and END', () => {
  test('set, removed, undone', () => {
    const at = ({ chart }: EditorState) => [chart.startSec, chart.endMs];
    const state = setEnd(setStart(plain, 0.9), 5000);
    assert.deepEqual([...at(state), steps(state), state.revision], [0.9, 5000, 2, 2]);
    assert.deepEqual([at(setStart(state, null)), at(setEnd(state, null))], [[null, 5000], [0.9, null]]);
    assert.deepEqual([at(undo(state)), at(undo(undo(state))), at(redo(undo(state)))], [[0.9, null], [null, null], [0.9, 5000]]);
    assert.equal(setStart(state, 0.9), state);
    assert.equal(setEnd(state, 5000), state);
  });

  test('START not after the first note; GAP or a moved note can bring that about later', () => {
    assert.equal(firstNoteSec(plain), 1);
    assert.equal(notice(setStart(plain, 1.01)), 'startAfterFirstNote');
    assert.equal(notice(setStart(plain, -1)), 'beforeSong');
    const state = setStart(plain, 1);
    assert.equal(startPastFirstNote(state), false);
    assert.equal(startPastFirstNote(moveNotes(select(state, 0), { beats: -1 })), true);
    assert.equal(setStart(open([]), 99).chart.startSec, 99);
  });
});

describe('picking on the canvas', () => {
  test('GAP and the downbeat on a grid line, START and END exactly where clicked', () => {
    const clicked = (mode: 'gap' | 'downbeat' | 'start' | 'end', beat: number, step?: number) => pick(togglePick(plain, mode), beat, step);
    assert.equal(clicked('gap', 4.4).chart.gapMs, 1200);
    assert.equal(clicked('gap', 5, 4).chart.gapMs, 1200);
    assert.equal(clicked('downbeat', 4.4).chart.metronome.anchorBeat, 4);
    assert.equal(clicked('start', -0.5).chart.startSec, 0.975);
    assert.equal(clicked('end', 20.5).chart.endMs, 2025);
    assert.equal(clicked('end', 20.5).pickMode, null);
  });

  test('refused, the mode goes on; where it is already, it ends', () => {
    const refused = pick(togglePick(plain, 'start'), 3);
    assert.deepEqual([refused.pickMode, notice(refused)], ['start', 'startAfterFirstNote']);
    const same = pick(togglePick(plain, 'gap'), 0);
    assert.deepEqual([same.pickMode, steps(same)], [null, 0]);
    assert.equal(pick(plain, 3), plain);
  });

  test('the same command again cancels; another one takes over', () => {
    const state = togglePick(addFlag(plain, 3), 'gap');
    assert.deepEqual([state.pickMode, selected(state)], ['gap', 'none']);
    assert.equal(togglePick(state, 'gap').pickMode, null);
    assert.equal(togglePick(state, 'end').pickMode, 'end');
    assert.deepEqual(selected(togglePick(select(plain, 1), 'gap')), [1]);
  });
});
