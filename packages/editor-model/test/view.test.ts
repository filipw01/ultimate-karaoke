import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pitchRange, scrollRange } from '../src/index.ts';
import { open } from './helpers.ts';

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
