import assert from 'node:assert/strict';
import { test } from 'node:test';
import { addCleanup, addFlag, aroundSelection, lineAt, pitchRange, scrollRange, setActiveSinger } from '../src/index.ts';
import { open, select } from './helpers.ts';

test('the pitches to show: around the notes, two octaves at least', () => {
  const range = (...pitches: number[]) => pitchRange(open(pitches.map((pitch, i) => `: ${i} 1 ${pitch} a`)));
  assert.deepEqual([range(50, 80), range(60, 64), range(60, 65), range()],
    [{ min: 44, max: 86 }, { min: 50, max: 74 }, { min: 50, max: 75 }, { min: 48, max: 72 }]);
});

test('the beats to scroll through', () => {
  assert.deepEqual(scrollRange(open([': 0 4 60 a'], { audio_duration: 10 })), { from: -22, to: 180 });
  assert.deepEqual(scrollRange(open([': 996 4 60 a'], { audio_duration: 10 })), { from: -22, to: 1050 });
  assert.deepEqual(scrollRange(open([], { audio_duration: 1 })), { from: -22, to: 78 });
});

test('the line at a beat, or the next one, or the last; in a duet of the active singer', () => {
  const song = open([': 0 4 60 a', ': 6 4 60 b_', '- 12', ': 20 4 60 c', ': 30 5 60 d_']);
  assert.deepEqual([-5, 5, 9.9, 10, 25, 99].map(beat => lineAt(song, beat)!.from), [0, 0, 0, 20, 20, 20]);
  assert.deepEqual(lineAt(song, 22), { from: 20, to: 35 });
  assert.equal(lineAt(open([]), 0), null);
  const duet = open(['P1', ': 0 4 60 a_', '- 10', ': 20 4 60 c_', 'P2', ': 5 20 60 b_', '- 27', ': 30 4 60 d_']);
  assert.deepEqual([lineAt(duet, 12), lineAt(setActiveSinger(duet, 2), 12)], [{ from: 20, to: 24 }, { from: 5, to: 25 }]);
});

test('what is played around the selection: a second before and after it, inside the song', () => {
  const song = open([': 40 4 60 a', ': 50 10 60 b_', '- 70'], { audio_duration: 5 });
  assert.deepEqual(aroundSelection(select(song, 0, 1), 0), { startMs: 2000, endMs: 5000 });
  assert.deepEqual(aroundSelection(select(song, 0), 0), { startMs: 2000, endMs: 4200 });
  assert.deepEqual(aroundSelection(select(song, 2), 0), { startMs: 3500, endMs: 5000 }, 'a line break');
  assert.deepEqual(aroundSelection(addFlag(song, 20), 0), { startMs: 1000, endMs: 3000 });
  assert.deepEqual(aroundSelection(addCleanup(song, 2000), 0), { startMs: 1000, endMs: 3500 });
  assert.deepEqual(aroundSelection(song, 0), { startMs: 0, endMs: 2000 }, 'nothing selected: around the playhead');
});
