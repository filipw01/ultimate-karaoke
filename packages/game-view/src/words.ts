/** Which words of a line are hidden. As `uk-core`'s `lyrics_mask`. */
import type { LyricLine, LyricsHiding } from './core.ts';

/** For every character of a hidden word: the word keeps its length and the sweep its timing. */
const HIDDEN = '█';

/** Steps 1 to 4 show the first word, which tells the singers the line, and hide the last one of a longer line. */
export function isWordHidden(hiding: LyricsHiding, index: number, count: number): boolean {
  const isLast = index === count - 1;
  switch (hiding) {
    case 'None': return false;
    case 'All': return true;
    case 'LastWord': return index > 0 && isLast;
    case 'EveryThirdWord': return index > 0 && (isLast || (index + 1) % 3 === 0);
    case 'EveryOtherWord': return index > 0 && (isLast || (index + 1) % 2 === 0);
    case 'AllButFirstWord': return index > 0;
  }
}

/**
 * The line's syllables as they are shown. A word runs from one space to the next, also over several notes. What has no letter or digit ("~",
 * "-") is no word: it goes with the one before it, at the start with the first. Without any word only the last step hides it.
 */
export function maskedSyllables(line: LyricLine, hiding: LyricsHiding): string[] {
  const syllables = line.notes.map(n => n.syllable);
  if (hiding === 'None') return syllables;

  let count = 0;
  const wordAt = (syllables.join('').match(/\S+|\s+/gu) ?? []).flatMap(run => {
    if (/[\p{Alphabetic}\p{N}]/u.test(run)) count++;
    return Array.from(run, () => Math.max(0, count - 1));
  });
  let at = 0;
  return syllables.map(syllable => Array.from(syllable, letter => {
    const word = wordAt[at++]!;
    const isHidden = hiding === 'All' || (count > 0 && isWordHidden(hiding, word, count));
    return isHidden && !/\s/u.test(letter) ? HIDDEN : letter;
  }).join(''));
}

/** Arabic, Hebrew and their relatives, by the first letter that has a direction. */
export const isRightToLeft = (text: string): boolean => /^[^\p{L}]*[\p{Script=Hebrew}\p{Script=Arabic}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}]/u.test(text);
