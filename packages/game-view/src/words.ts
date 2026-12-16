/** The playback modes that hide words. */
import type { LyricLine, PlaybackMode } from './core.ts';

const HIDDEN = '█';

/** The line's syllables, with the letters of hidden words as blocks. Spaces stay. */
export function maskedSyllables(line: LyricLine, mode: PlaybackMode): string[] {
  const syllables = line.notes.map(n => n.syllable);
  if (mode !== 'FirstWord' && mode !== 'WordBlackout') return syllables;

  let word = -1;
  let inWord = false;
  const letters = syllables.map(text => [...text].map(letter => {
    const space = /\s/u.test(letter);
    if (!space && !inWord) word++;
    inWord = !space;
    return { letter, space, word };
  }));
  const last = word;
  const hides = (index: number) => (mode === 'FirstWord' ? index > 0 : index === 2 || index === last);
  return letters.map(text => text.map(l => (!l.space && hides(l.word) ? HIDDEN : l.letter)).join(''));
}

/** Arabic, Hebrew and their relatives, by the first letter that has a direction. */
export const isRightToLeft = (text: string): boolean => /^[^\p{L}]*[\p{Script=Hebrew}\p{Script=Arabic}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}]/u.test(text);
