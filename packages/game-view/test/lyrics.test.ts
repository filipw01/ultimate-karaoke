import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { measureLine, sweptTo, voicesAt, voicesOf } from '../src/lyrics.ts';
import { isRightToLeft, maskedSyllables } from '../src/words.ts';
import { line, note, phrasesAt, track } from './helpers.ts';

const words = (...syllables: string[]) => line(...syllables.map((s, i) => note(i * 4, 4, 0, s)));

describe('hidden words', () => {
  const song = words('Twin', 'kle ', 'lit', 'tle ', 'star ', 'how ', 'I');
  test('all but the first', () =>
    assert.deepEqual(maskedSyllables(song, 'FirstWord'), ['Twin', 'kle ', '███', '███ ', '████ ', '███ ', '█']));
  test('the third and the last', () =>
    assert.deepEqual(maskedSyllables(song, 'WordBlackout'), ['Twin', 'kle ', 'lit', 'tle ', '████ ', 'how ', '█']));
  test('a space inside a syllable and before one separates words', () =>
    assert.deepEqual(maskedSyllables(words('a b', ' c', 'd'), 'FirstWord'), ['a █', ' █', '█']));
  test('other modes hide nothing', () => {
    for (const mode of ['Normal', 'NoLyrics', 'SpeedRound'] as const) assert.equal(maskedSyllables(song, mode).join(''), 'Twinkle little star how I');
  });
  test('a line without notes', () => assert.deepEqual(maskedSyllables(line(), 'WordBlackout'), []));
});

describe('the sweep', () => {
  const song = track(words('Ka', 'ra', 'oke'), words('next ', 'one'));
  const lyric = measureLine(song, song.lines[0]!, 'Normal', text => text.length * 10);
  test('moves through the syllables', () => assert.deepEqual([-5, 0, 2, 4, 6, 12, 99].map(beat => sweptTo(lyric, beat)), [0, 0, 10, 20, 30, 70, 70]));
  test('waits between notes', () => {
    const gap = track(line(note(0, 2, 0, 'a'), note(10, 2, 0, 'b')));
    assert.equal(sweptTo(measureLine(gap, gap.lines[0]!, 'Normal', text => text.length * 10), 6), 10);
  });
  test('knows the next line, also hidden', () => {
    assert.equal(lyric.next, 'next one');
    assert.equal(measureLine(song, song.lines[0]!, 'FirstWord', () => 0).next, 'next ███');
    assert.equal(measureLine(song, song.lines[1]!, 'Normal', () => 0).next, '');
  });
  test('letters are measured together, as they are drawn', () => {
    const asked: string[] = [];
    measureLine(song, song.lines[0]!, 'Normal', text => asked.push(text));
    assert.deepEqual(asked, ['Ka', 'Kara', 'Karaoke']);
  });
  test('knows scripts that are read from the right', () =>
    assert.deepEqual(['شكرا', '“שלום', 'Merci', 'ありがとう', '', '12 a'].map(isRightToLeft), [true, true, false, false, false, false]));
});

describe('voices', () => {
  const [one, two] = [phrasesAt(0, 100), phrasesAt(50, 102)];
  test('each sung voice once, in its first singer\'s colour', () => {
    const lanes = [{ voice: 1, color: 'red' }, { voice: 1, color: 'blue' }, { voice: 0, color: 'green' }];
    assert.deepEqual(voicesOf(lanes, [one, two]), [{ track: two, color: 'red' }, { track: one, color: 'green' }]);
  });
  test('all without a singer', () => assert.deepEqual(voicesOf([], [one, two]), [{ track: one, color: null }, { track: two, color: null }]));
  test('who sings, both together, or who sings next', () => {
    const voices = [{ name: 'a', track: one }, { name: 'b', track: two }];
    const names = (beat: number) => voicesAt(voices, beat, 10).map(v => v.name).join('');
    assert.deepEqual([2, 20, 45, 60, 95, 103, 105, 200].map(names), ['a', 'b', 'b', 'a', 'ab', 'ab', 'b', 'a']);
  });
});
