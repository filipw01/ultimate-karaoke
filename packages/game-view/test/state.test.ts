import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { isMoving } from '../src/screen.ts';
import { segmentEnd } from '../src/sung.ts';
import { aheadSec, clockText, elapsedSec, playedShare, remainingSec, speedText, syncFlashOn } from '../src/timing.ts';
import { receive } from '../src/index.ts';
import { laneOf, line, note, right, screenAfter, songOf, stageOf, tickAt, track } from './helpers.ts';

describe('what was sung', () => {
  const one = note(0, 4);
  const rap = note(4, 2, 0, 'x', 'Rap');
  const free = note(6, 2, 0, 'x', 'Freestyle');
  const screen = () => screenAfter(songOf([track(line(one, rap, free))]), tickAt(-1));
  const sungOf = (s: ReturnType<typeof screen>, n = one) => s.song!.lanes[0]!.notes.get(n);

  test('beats in a row are one piece, and wrong ones on another row a new one', () => {
    const s = screen();
    receive(s, tickAt(1, { beats: [0, 0, 1, 0, 0, 1, 0, 3, 0, 2, 0, 3.4, 0, 3, 0, 5] }));
    assert.deepEqual(sungOf(s)!.segments.map(x => [x.from, x.to, x.correct, x.rowPitch]), [[0, 1, true, 0], [1, 3, false, 3], [3, 4, false, 5]]);
  });
  test('a silent beat leaves a gap', () => {
    const s = screen();
    receive(s, tickAt(1, { beats: [...right(0, 1), ...right(2, 4)] }));
    assert.deepEqual(sungOf(s)!.segments.map(x => [x.from, x.to]), [[0, 1], [2, 4]]);
    assert.equal(sungOf(s)!.perfect, false);
  });
  test('a beat told again counts as told last', () => {
    const s = screen();
    receive(s, tickAt(0.1, { beats: [0, 0, 0, 3] }));
    receive(s, tickAt(0.12, { beats: right(0, 1) }));
    assert.deepEqual(sungOf(s)!.segments.map(x => x.correct), [true]);
  });
  test('a note flares when half of it is right, and that moment stays', () => {
    const s = screen();
    receive(s, tickAt(0.1, { beats: right(0, 1) }));
    assert.equal(sungOf(s)!.correctSinceSec, null);
    receive(s, tickAt(0.2, { beats: right(1, 2) }));
    receive(s, tickAt(0.4, { beats: right(2, 4) }));
    assert.equal(sungOf(s)!.correctSinceSec, 0.2);
    assert.equal(sungOf(s)!.perfect, true);
  });
  test('rap remembers its first hit, freestyle has no score', () => {
    const s = screen();
    receive(s, tickAt(0.5, { beats: right(4, 8) }));
    assert.equal(sungOf(s, rap)!.hitAtSec, 0.5);
    assert.deepEqual({ ...sungOf(s, free)!, segments: 1 }, { segments: 1, perfect: false, correctSinceSec: null, hitAtSec: null });
  });
  test('the first tick tells what was sung before: nothing flares', () => {
    const s = screenAfter(songOf([track(line(one))]), tickAt(5, { beats: right(0, 4) }));
    assert.equal(sungOf(s)!.correctSinceSec, -Infinity);
  });
  test('the song sent again starts anew', () => {
    const s = screen();
    receive(s, tickAt(1, { beats: right(0, 4), scores: [500] }));
    receive(s, songOf([track(line(one))]));
    assert.deepEqual([s.tick, s.song!.lanes[0]!.score, s.song!.lanes[0]!.beats.size], [null, 0, 0]);
  });
  test('the beat being sung ends at the sung beat', () => {
    const segment = { from: 2, to: 5, correct: true, rowPitch: 0 };
    assert.deepEqual([4.25, 5.5, 3.5].map(beat => segmentEnd(segment, beat)), [4.25, 5, 5]);
  });
  test('beats and phrases of unknown lanes are ignored, an unknown voice is an error', () => {
    const s = screen();
    receive(s, tickAt(1, { beats: right(0, 4, 3) }));
    receive(s, { type: 'phrase', lane: 3, atSec: 1, rating: 8, full: true });
    assert.equal(s.song!.lanes[0]!.beats.size, 0);
    assert.throws(() => screenAfter(songOf([track(line(one))], [laneOf(1, 1)])), /voice 1/);
  });
});

describe('time', () => {
  test('the view goes on between ticks, at the speed of the song', () => {
    assert.equal(aheadSec(tickAt(10), 10.05).toFixed(3), '0.050');
    assert.equal(aheadSec(tickAt(10, { speed: 0.5 }), 10.1).toFixed(3), '0.050');
    assert.equal(aheadSec(tickAt(10, { running: false }), 12), 0);
    assert.equal(aheadSec(tickAt(10), 9.9), 0, 'a message from the future');
    assert.equal(aheadSec(tickAt(10), 60), 0.5, 'the core hangs');
  });
  // As in song_timeline_tests.
  test('elapsed, remaining and progress', () => {
    const span = { startSec: 4, endSec: 104 };
    assert.deepEqual([54, 0, 200].map(s => playedShare(span, s)), [0.5, 0, 1]);
    assert.deepEqual([54, 200].map(s => remainingSec(span, s)), [50, 0]);
    assert.equal(elapsedSec(span, 14), 10);
    assert.equal(playedShare({ startSec: 50, endSec: 50 }, 60), 0);
  });
  test('texts', () => {
    assert.deepEqual([0, 59.9, 187].map(clockText), ['0:00', '0:59', '3:07']);
    assert.deepEqual([0.75, 1.5, 2, 1.123].map(speedText), ['0.75×', '1.5×', '2×', '1.12×']);
  });
  test('the sync test flashes when the click is heard', () => {
    assert.deepEqual([0, 0.05, 0.11, 1.01, 0.9].map(s => syncFlashOn(s, 0)), [true, true, false, true, false]);
    assert.deepEqual([0.1, 0.25, 0.35, 1.25].map(s => syncFlashOn(s, 200)), [false, true, false, true]);
  });
});

test('whether the next frame differs by itself', () => {
  const s = screenAfter();
  const moving = (now = 0) => isMoving(s, now);
  assert.equal(moving(), false);
  receive(s, stageOf('Countdown'));
  assert.equal(moving(), false);
  receive(s, stageOf('Paused'));
  assert.equal(moving(), true, 'the meters move');
  const row = { playerId: 1, name: 'A', micName: 'Mic', color: 'blue' as const, mark: 'plain' as const, score: 10, possibleScore: 10, place: 1, difficulty: 'Easy' as const, points: [0] };
  receive(s, { type: 'score', atCoreSec: 100, rows: [row], stoppedAtSec: null, skippedNotes: false, speed: 1, countsAsPlay: true, graph: { startSec: 0, endSec: 0, atSec: [], skipped: [] } });
  receive(s, stageOf('Score'));
  assert.deepEqual([101, 102, 102.4].map(moving), [true, true, false], 'counting, crown, done');
  receive(s, { type: 'score', atCoreSec: 100, rows: [{ ...row, score: 0, place: 0 }], stoppedAtSec: null, skippedNotes: false, speed: 1, countsAsPlay: true, graph: { startSec: 0, endSec: 0, atSec: [], skipped: [] } });
  assert.deepEqual([102, 103].map(moving), [true, false], 'nobody scored: the graphs still come');
  receive(s, { type: 'syncTest', running: true, firstClickCoreSec: null, latencyMs: 0 });
  assert.equal(moving(200), true);
  receive(s, { type: 'syncTest', running: false, firstClickCoreSec: null, latencyMs: 0 });
  assert.equal(moving(200), false);
});
