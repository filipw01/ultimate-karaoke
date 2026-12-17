import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { arrange, inOctaveOfNotes, menuTargetAt, sungBlocks } from '../src/index.ts';
import type { PitchTrack, SungOptions } from '../src/index.ts';
import { open, stageOf, yOf } from './helpers.ts';

// A beat is 50 ms, beat 0 at 1000 ms: sung from 1500, 1700 and 2500 on
const song = open([': 10 4 60 a', '* 14 4 62 b_', '- 25', 'R 30 2 64 c_']);
const { sung: notes } = arrange(song);
const track = (...frames: [ms: number, pitch: number][]): PitchTrack =>
  ({ timesMs: frames.map(f => f[0]), pitches: frames.map(f => f[1]), stepMs: 50 });
const blocks = (voice: PitchTrack, options: Partial<SungOptions> = {}) =>
  [...sungBlocks(song, notes, voice, { tolerance: 1, between: false, ...options })].map(b => `${b.fromMs}-${b.toMs} ${b.pitch} ${b.hit ?? 'miss'}`);

describe('what is sung on the notes', () => {
  test('a hit lies on its note in any octave, a miss in the octave nearest to it; what looks the same is one block', () => {
    assert.deepEqual(blocks(track([1500, 60], [1550, 49], [1600, 63], [1650, 75], [1700, 62], [2500, 64])),
      ['1500-1600 60 normal', '1600-1700 63 miss', '1700-1750 62 golden', '2500-2550 64 rap']);
  });

  test('the tolerance: hard, medium, easy', () => {
    const beside = track([1500, 61], [1550, 62], [1600, 63]);
    assert.deepEqual([1, 2, 3].map(tolerance => blocks(beside, { tolerance }).filter(b => b.endsWith('normal'))),
      [['1500-1550 60 normal'], ['1500-1600 60 normal'], ['1500-1650 60 normal']]);
    assert.deepEqual(blocks(track([1500, 61.5])), ['1500-1550 62 miss'], 'half way to the next one');
  });

  test('between the notes only if asked; a pause begins another block', () => {
    const voice = track([1400, 60], [1500, 60], [1600, 60], [2000, 76]);
    assert.deepEqual(blocks(voice), ['1500-1550 60 normal', '1600-1650 60 normal']);
    assert.deepEqual(blocks(voice, { between: true }), ['1400-1450 60 miss', '1500-1550 60 normal', '1600-1650 60 normal', '2000-2050 64 miss']);
  });

  test('a moved note is compared anew: the voice is kept as it was sung', () => {
    const voice = track([1500, 64]);
    assert.deepEqual(blocks(voice), ['1500-1550 64 miss']);
    assert.deepEqual([...sungBlocks(song, notes.map(n => ({ ...n, pitch: 64 })), voice, { tolerance: 1, between: false })].map(b => b.hit), ['normal']);
  });
});

test('a trace sung an octave lower is where it is drawn, for the menu too', () => {
  const low = track([1500, 48], [2000, 52], [2050, 52]);
  const shown = inOctaveOfNotes(song, notes, low);
  assert.deepEqual([...shown.pitches as Float32Array], [60, 64, 64]);
  const press = { x: 206, y: yOf(64) };
  assert.deepEqual(menuTargetAt(stageOf(song), press, shown), { on: 'empty', beat: 21, pitch: 64, traced: { beat: 20, pitch: 64, duration: 1 } });
  assert.equal(inOctaveOfNotes(song, [], low), low);
});
