//! Pure geometry for the beamer's note lane; the interface multiplies the 0..1 values by pixels.

use crate::songs::{LyricLine, Note, NoteTrack};

pub fn row_count(players_on_screen: usize) -> i32 {
    if players_on_screen <= 2 { 16 } else { 12 }
}

/// Average pitch of a phrase — the lane is centred on it.
pub fn average_us_pitch(line: &LyricLine) -> f64 {
    let pitches: Vec<f64> = line.notes.iter().filter(|n| n.is_scorable()).map(|n| f64::from(n.us_pitch)).collect();
    if pitches.is_empty() { 0.0 } else { pitches.iter().sum::<f64>() / pitches.len() as f64 }
}

/// Row (0 = top) for a pitch, wrapping by octaves until it fits the visible window around `average_us_pitch`.
pub fn pitch_to_row(us_pitch: i32, average_us_pitch: f64, row_count: i32) -> i32 {
    let half = f64::from(row_count) / 2.0;
    let min = (average_us_pitch - half).floor() as i32;
    let max = min + row_count - 1;
    let mut pitch = us_pitch;
    while pitch > max {
        pitch -= 12;
    }

    while pitch < min {
        pitch += 12;
    }

    let offset = f64::from(pitch) - average_us_pitch;
    ((half + offset).ceil() as i32 - row_count).abs() - 1
}

/// Horizontal extent of a note within its phrase, both 0..1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteSpan {
    pub x: f64,
    pub width: f64,
}

pub fn note_span(note: &Note, line: &LyricLine) -> NoteSpan {
    let phrase_start = f64::from(line.first_note_beat());
    let phrase_beats = (f64::from(line.end_beat()) - phrase_start).max(1.0);
    NoteSpan { x: (f64::from(note.start_beat) - phrase_start) / phrase_beats, width: f64::from(note.length_beats) / phrase_beats }
}

/// How long a phrase shows around its notes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LineTiming {
    /// Keeps a phrase active past its end so late mic data still lands in it, but never past the next phrase's first
    /// note: the singer must see what comes before singing it.
    pub extend_beats: f64,
    /// When set, an upcoming phrase only shows that close to its start, and nothing shows after the last one: a duet
    /// voice that is silent for a while has an empty lane, not its next phrase all along.
    pub lead_in_beats: Option<f64>,
}

/// The phrase to show at `beat`: the one containing it, else the next upcoming one, else the last.
pub fn active_line(track: &NoteTrack, beat: f64, timing: LineTiming) -> Option<&LyricLine> {
    let lines = &track.lines;
    for (i, line) in lines.iter().enumerate() {
        let end_beat = f64::from(line.end_beat());
        let gap_beats = lines.get(i + 1).map_or(f64::MAX, |next| f64::from(next.first_note_beat()) - end_beat);
        if beat < end_beat + timing.extend_beats.min(gap_beats) {
            let too_early = timing.lead_in_beats.is_some_and(|lead_in| beat < f64::from(line.first_note_beat()) - lead_in);
            return (!too_early).then_some(line);
        }
    }

    lines.last().filter(|_| timing.lead_in_beats.is_none())
}
