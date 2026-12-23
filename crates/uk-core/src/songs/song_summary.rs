use serde::{Deserialize, Serialize};

use super::{NoteTrack, NoteType, Song};
use crate::timing::beat_math;

/// What the Details popup tells the host about a song's notes: how long the singing lasts, solo or duet, how much is
/// golden / rap / freestyle, and the pitch range ("can I sing this?").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongSummary {
    pub singing_ends_sec: f64,
    pub tracks: usize,
    pub phrases: usize,
    pub notes: usize,
    /// Share of the scorable beats that are golden, 0–1.
    pub golden_share: f64,
    pub rap_notes: usize,
    pub freestyle_notes: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lowest_note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highest_note: Option<String>,
}

impl SongSummary {
    pub fn is_duet(&self) -> bool {
        self.tracks > 1
    }

    pub fn of(song: &Song, tracks: &[NoteTrack]) -> Self {
        let notes = || tracks.iter().flat_map(NoteTrack::all_notes);
        let beats = |golden_only: bool| {
            notes().filter(|n| n.is_scorable() && (n.is_golden() || !golden_only)).map(|n| i64::from(n.length_beats)).sum::<i64>()
        };
        // Rap notes have no real pitch; they would widen the range for nothing.
        let pitches = || notes().filter(|n| n.is_scorable() && !n.is_rap()).map(|n| n.us_pitch);
        let scorable_beats = beats(false);

        Self {
            singing_ends_sec: match notes().map(|n| n.end_beat()).max() {
                Some(last_beat) if song.bpm > 0.0 => beat_math::seconds_at(f64::from(last_beat), song.bpm, song.gap_ms),
                _ => 0.0,
            },
            tracks: tracks.len(),
            phrases: tracks.iter().flat_map(|t| &t.lines).filter(|l| !l.notes.is_empty()).count(),
            notes: notes().count(),
            golden_share: if scorable_beats == 0 { 0.0 } else { beats(true) as f64 / scorable_beats as f64 },
            rap_notes: notes().filter(|n| n.is_rap()).count(),
            freestyle_notes: notes().filter(|n| n.note_type == NoteType::Freestyle).count(),
            lowest_note: pitches().min().map(note_name),
            highest_note: pitches().max().map(note_name),
        }
    }
}

/// UltraStar pitch (0 = C4) as a note name with octave: 0 → "C4", -3 → "A3", 13 → "C#5".
pub fn note_name(us_pitch: i32) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let midi = i64::from(us_pitch) + 60;
    format!("{}{}", NAMES[midi.rem_euclid(12) as usize], midi.div_euclid(12) - 1)
}
