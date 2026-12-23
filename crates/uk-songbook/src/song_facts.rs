//! What a phone shows of one song before it is chosen (docs/ui, rule 17): its words, where its chorus is, how often it was
//! sung and what the phones thought of it.

use std::collections::HashMap;

use serde::{Serialize, Serializer};
use uk_core::songs::NoteTrack;

/// How often a song was sung, and its ratings. In JSON an array, as there may be hundreds: times sung, phones that rated
/// it, how they liked it, how well words and notes fit (averages, 1–5, or null), and 1 for a favourite.
/// Favourites are here and not in the catalog, which every phone would have to load anew with each of them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SongNumbers {
    pub plays: usize,
    pub rated: usize,
    pub liked: Option<f64>,
    pub accuracy: Option<f64>,
    /// Marked at the TV.
    pub favourite: bool,
}

impl Serialize for SongNumbers {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (self.plays, self.rated, self.liked, self.accuracy, u8::from(self.favourite)).serialize(serializer)
    }
}

/// By song id; a song nobody sang, rated or marked is missing.
pub type AllNumbers = HashMap<String, SongNumbers>;

/// One line of the words. In JSON an array: the text, and in a duet whose it is (0 or 1, null: both).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordsLine {
    pub text: String,
    pub voice: Option<i32>,
}

impl Serialize for WordsLine {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (&self.text, self.voice).serialize(serializer)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SongWords {
    /// At least one line.
    Lines(Vec<WordsLine>),
    /// It has no chart that can be read.
    None,
    /// Not right now: USDB is away.
    Later,
}

impl SongWords {
    /// The lines of both voices in the order they are sung. One that both sing at the same time comes once.
    pub fn of(tracks: &[NoteTrack]) -> Self {
        let mut lines: Vec<(i32, WordsLine)> = Vec::new();
        for track in tracks {
            for line in &track.lines {
                let text: String = line.notes.iter().map(|note| note.syllable.as_str()).collect();
                // "~" is a held vowel
                let text = text.replace('~', "").split_whitespace().collect::<Vec<_>>().join(" ");
                if text.is_empty() {
                    continue;
                }
                let at = line.first_note_beat();
                let twin = lines.iter_mut().find(|(beat, other)| {
                    *beat == at && other.text == text && other.voice.is_some_and(|voice| voice != track.player)
                });
                match twin {
                    Some((_, twin)) => twin.voice = None,
                    None => lines.push((at, WordsLine { text, voice: Some(track.player) })),
                }
            }
        }
        lines.sort_by_key(|(beat, _)| *beat);
        if lines.is_empty() { Self::None } else { Self::Lines(lines.into_iter().map(|(_, line)| line).collect()) }
    }
}
