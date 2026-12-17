//! Which words of a lyrics line a [`LyricsHiding`] step hides, and the line's syllables as the displays show them
//! (`packages/game-view` does the same on the page).
//!
//! Words, not syllables: a word runs from one space to the next (the parser keeps the spaces) and may be split over
//! several notes; each line counts its own words (each voice of a duet has its own lines). A run without a letter or digit
//! ("~", "-", ",") is no word of its own: it goes with the word before it (at the start of a line, the one after), so a
//! held "~" after a space never counts as the line's last word.

use super::LyricsHiding;
use crate::songs::LyricLine;

/// Stands in for every character of a hidden word: the word keeps its length and the sweep its timing.
pub const BLOCK: char = '█';

/// Whether word `index` (0-based) of a line of `count` words is hidden. Steps 1–4 always show the first word and hide the
/// last of a longer line; with that, no step hides fewer words of a line than the step before, short lines included (a
/// one-word line shows its word until step 5).
pub fn is_word_hidden(hiding: LyricsHiding, index: usize, count: usize) -> bool {
    let is_last = index + 1 == count;
    match hiding {
        LyricsHiding::None => false,
        LyricsHiding::All => true,
        // The first word tells the singers which line it is.
        _ if index == 0 => false,
        LyricsHiding::LastWord => is_last,
        LyricsHiding::EveryThirdWord => is_last || (index + 1).is_multiple_of(3),
        LyricsHiding::EveryOtherWord => is_last || (index + 1).is_multiple_of(2),
        LyricsHiding::AllButFirstWord => true,
    }
}

/// The line's syllables, one per note, as shown at `hiding`: every character of a hidden word replaced by [`BLOCK`],
/// spaces kept. The last step hides every character but the spaces, word or not.
pub fn apply(line: &LyricLine, hiding: LyricsHiding) -> Vec<String> {
    let syllables = line.notes.iter().map(|n| n.syllable.as_str());
    if hiding == LyricsHiding::None {
        return syllables.map(str::to_owned).collect();
    }

    let words = Words::of(&line.notes.iter().map(|n| n.syllable.as_str()).collect::<String>());
    let mut word_at = words.at.iter();
    let mut show = |c: char| {
        let word = word_at.next().copied().flatten();
        let hidden = hiding == LyricsHiding::All || word.is_some_and(|w| is_word_hidden(hiding, w, words.count));
        if hidden && !c.is_whitespace() { BLOCK } else { c }
    };
    syllables.map(|syllable| syllable.chars().map(&mut show).collect()).collect()
}

struct Words {
    count: usize,
    /// Per character of the line: the word it belongs to. `None` for spaces and in a line without words.
    at: Vec<Option<usize>>,
}

impl Words {
    fn of(text: &str) -> Self {
        let mut count = 0_usize;
        let mut at = Vec::with_capacity(text.len());
        for piece in text.split_inclusive(char::is_whitespace) {
            let run = piece.trim_end();
            if run.chars().any(char::is_alphanumeric) {
                count += 1;
            }

            // A run without letters goes with the word before it; before the first word, with the first word.
            let owner = count.saturating_sub(1);
            at.extend(piece.chars().map(|c| (!c.is_whitespace()).then_some(owner)));
        }

        if count == 0 {
            at.fill(None);
        }

        Self { count, at }
    }
}
