import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { measureLine, sweptTo, voicesAt, voicesOf } from '../src/lyrics.ts';
import type { LyricsHiding } from '../src/core.ts';
import { isRightToLeft, isWordHidden, maskedSyllables } from '../src/words.ts';
import { line, note, phrasesAt, track } from './helpers.ts';

const words = (...syllables: string[]) => line(...syllables.map((s, i) => note(i * 4, 4, 0, s)));

// The tests of `uk-core`'s `lyrics_mask`.
describe('hidden words', () => {
  const shown = (hiding: LyricsHiding, ...syllables: string[]) => maskedSyllables(words(...syllables), hiding);
  const check = (syllables: readonly string[], rows: Partial<Record<LyricsHiding, string>>) => {
    for (const [hiding, expected] of Object.entries(rows)) assert.equal(shown(hiding as LyricsHiding, ...syllables).join(''), expected, hiding);
  };

  test('eight words: each step hides its own', () => check(['I ', 'just ', 'called ', 'to ', 'say ', 'I ', 'love ', 'you'], {
    None: 'I just called to say I love you', LastWord: 'I just called to say I love ███', EveryThirdWord: 'I just ██████ to say █ love ███',
    EveryOtherWord: 'I ████ called ██ say █ love ███', AllButFirstWord: 'I ████ ██████ ██ ███ █ ████ ███', All: '█ ████ ██████ ██ ███ █ ████ ███',
  }));
  test('one word shows until all is hidden', () =>
    check(['Yeah'], { None: 'Yeah', LastWord: 'Yeah', EveryThirdWord: 'Yeah', EveryOtherWord: 'Yeah', AllButFirstWord: 'Yeah', All: '████' }));
  test('two words: the last is hidden from step one', () => check(['Oh ', 'ba', 'by'], {
    None: 'Oh baby', LastWord: 'Oh ████', EveryThirdWord: 'Oh ████', EveryOtherWord: 'Oh ████', AllButFirstWord: 'Oh ████', All: '██ ████',
  }));
  test('three words', () => check(['Let ', 'it ', 'be'], {
    LastWord: 'Let it ██', EveryThirdWord: 'Let it ██', EveryOtherWord: 'Let ██ ██', AllButFirstWord: 'Let ██ ██', All: '███ ██ ██',
  }));
  test('four words', () => check(['We ', 'will ', 'rock ', 'you'], {
    LastWord: 'We will rock ███', EveryThirdWord: 'We will ████ ███', EveryOtherWord: 'We ████ rock ███', AllButFirstWord: 'We ████ ████ ███',
    All: '██ ████ ████ ███',
  }));
  test('a word over several syllables is hidden in all of them, the spaces stay', () =>
    assert.deepEqual(shown('EveryOtherWord', 'Hel', 'lo ', 'dark', 'ness ', 'my ', 'old ', 'fri', 'end'), ['Hel', 'lo ', '████', '████ ', 'my ', '███ ', '███', '███']));
  test('spaces before the words count the same', () => assert.deepEqual(shown('LastWord', 'Hel', 'lo', ' world'), ['Hel', 'lo', ' █████']));
  test('of two words in a syllable only the hidden one', () =>
    assert.deepEqual(shown('EveryOtherWord', 'and I ', 'love ', 'you'), ['and █ ', 'love ', '███']));
  test('a held note after a space is not the last word', () => assert.deepEqual(shown('LastWord', 'I ', 'love ', 'you ', '~'), ['I ', 'love ', '███ ', '█']));
  test('a dash between syllables goes with the word before it', () =>
    assert.deepEqual(shown('EveryOtherWord', 'You ', 'clo ', '- ', 'se'), ['You ', '███ ', '█ ', '██']));
  test('a dash before the first word goes with it', () => {
    assert.deepEqual(shown('AllButFirstWord', '- ', 'Hey ', 'you'), ['- ', 'Hey ', '███']);
    assert.deepEqual(shown('All', '- ', 'Hey ', 'you'), ['█ ', '███ ', '███']);
  });
  test('punctuation is part of its word', () => check(['Hello, ', 'world!'], { LastWord: 'Hello, ██████' }));
  test('a line without words is only hidden at the last step', () => check(['~', ' ~'], { AllButFirstWord: '~ ~', All: '█ █' }));
  test('no step hides fewer words than the one before; one to four hide the last and show the first', () => {
    const steps: readonly LyricsHiding[] = ['None', 'LastWord', 'EveryThirdWord', 'EveryOtherWord', 'AllButFirstWord', 'All'];
    for (let count = 1; count <= 40; count++) {
      const hidden = steps.map(step => Array.from({ length: count }, (_, i) => isWordHidden(step, i, count)));
      const counts = hidden.map(row => row.filter(Boolean).length);
      assert.deepEqual(counts, counts.toSorted((a, b) => a - b), `${count} words`);
      if (count > 1) for (const row of hidden.slice(1, 5)) assert.deepEqual([row[0], row.at(-1)], [false, true]);
    }
  });
  test('letters of every script are words, and one letter is one block', () => check(['ね', 'こ ', '𠮷', '野 ', '12'], { EveryOtherWord: 'ねこ ██ ██' }));
  test('a line without notes', () => assert.deepEqual(maskedSyllables(line(), 'All'), []));
});

describe('the sweep', () => {
  const song = track(words('Ka', 'ra', 'oke'), words('next ', 'one'));
  const lyric = measureLine(song, song.lines[0]!, 'None', text => text.length * 10);
  test('moves through the syllables', () => assert.deepEqual([-5, 0, 2, 4, 6, 12, 99].map(beat => sweptTo(lyric, beat)), [0, 0, 10, 20, 30, 70, 70]));
  test('waits between notes', () => {
    const gap = track(line(note(0, 2, 0, 'a'), note(10, 2, 0, 'b')));
    assert.equal(sweptTo(measureLine(gap, gap.lines[0]!, 'None', text => text.length * 10), 6), 10);
  });
  test('knows the next line, also hidden', () => {
    assert.equal(lyric.next, 'next one');
    assert.equal(measureLine(song, song.lines[0]!, 'AllButFirstWord', () => 0).next, 'next ███');
    assert.equal(measureLine(song, song.lines[1]!, 'None', () => 0).next, '');
  });
  test('letters are measured together, as they are drawn', () => {
    const asked: string[] = [];
    measureLine(song, song.lines[0]!, 'None', text => asked.push(text));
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
