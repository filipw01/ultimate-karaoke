//! 100 points per beat sung right (200 golden) and 1000 per line sung completely — not normalised to 10,000.

use crate::songs::{NoteTrack, NoteType};

pub const LINE_BONUS_POINTS: i32 = 1000;

pub fn points_per_beat(note_type: NoteType) -> i32 {
    match note_type {
        NoteType::Normal | NoteType::Rap => 100,
        NoteType::Golden | NoteType::RapGolden => 200,
        NoteType::Freestyle => 0,
    }
}

/// All scorable beats × their points + one line bonus per line that has scorable notes.
pub fn max_score(track: &NoteTrack) -> i32 {
    let beats: i32 = track.all_notes().map(|n| points_per_beat(n.note_type) * n.length_beats).sum();
    let scorable_lines = track.lines.iter().filter(|l| l.notes.iter().any(|n| n.is_scorable())).count();
    beats + LINE_BONUS_POINTS * scorable_lines as i32
}
