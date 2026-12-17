use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::score_rules::{LINE_BONUS_POINTS, max_score, points_per_beat};
use super::{Difficulty, pitch_matching};
use crate::songs::{LyricLine, Note, NoteTrack, NoteType};

/// What the engine publishes per player ~20×/s. Beamers keep their own incremental fill state from it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PitchTick {
    /// 1-based player slot.
    pub player_id: i32,
    /// Whole beat being evaluated (delay-adjusted), or -1 when not inside a note or silent.
    pub beat: i32,
    /// Smoothed MIDI note, -1 = silence.
    pub midi_note: f64,
    /// Beat counted as sung correctly (after the joker).
    pub correct: bool,
    /// First beat of a note — start a new fill segment.
    pub is_first_in_note: bool,
    /// Type of the note under evaluation.
    pub note_type: NoteType,
    /// UltraStar pitch to draw the sung fill on: the target when correct, the wrapped sung pitch otherwise.
    pub row_pitch: f64,
    /// Running score.
    pub score: i32,
    /// Achievable maximum for this track.
    pub max_score: i32,
}

/// Scoring for one player and one track. Feed one [`evaluate`](Self::evaluate) per tick; it records one result per
/// whole beat (the last tick wins) and derives the running score from those. Deterministic: the same samples always
/// yield the same score.
#[derive(Debug, Clone)]
pub struct PlayerScorer {
    player_id: i32,
    track: NoteTrack,
    tolerance_semitones: f64,
    max_score: i32,
    score: i32,
    /// Beats with a sung sample, and whether it was right.
    correct_at_beat: HashMap<i32, bool>,
    note_at_beat: HashMap<i32, SungNote>,
    joker: bool,
}

/// What judging a beat needs to know of its note.
#[derive(Debug, Clone, Copy)]
struct SungNote {
    note_type: NoteType,
    start_beat: i32,
    us_pitch: i32,
}

impl PlayerScorer {
    pub fn new(player_id: i32, track: NoteTrack, difficulty: Difficulty) -> Self {
        let note_at_beat = track
            .all_notes()
            .flat_map(|n| {
                let note = SungNote { note_type: n.note_type, start_beat: n.start_beat, us_pitch: n.us_pitch };
                (n.start_beat..n.end_beat()).map(move |beat| (beat, note))
            })
            .collect();
        Self {
            player_id,
            tolerance_semitones: difficulty.tolerance_semitones(),
            max_score: max_score(&track),
            score: 0,
            correct_at_beat: HashMap::new(),
            note_at_beat,
            joker: false,
            track,
        }
    }

    pub fn player_id(&self) -> i32 {
        self.player_id
    }

    pub fn track(&self) -> &NoteTrack {
        &self.track
    }

    pub fn score(&self) -> i32 {
        self.score
    }

    pub fn max_score(&self) -> i32 {
        self.max_score
    }

    /// The most this player could have scored up to `beat` (exclusive): every scorable beat before it, plus the bonus of
    /// every line that ended by then. At or past the last note: [`max_score`](Self::max_score). The score screen shows
    /// the score as a share of this, so stopping early does not look like a bad performance.
    pub fn max_score_until(&self, beat: f64) -> i32 {
        let whole_beat = beat.floor() as i32;
        let mut max = 0;
        for line in &self.track.lines {
            for n in &line.notes {
                let beats = whole_beat.saturating_sub(n.start_beat).min(n.length_beats).max(0);
                max += points_per_beat(n.note_type) * beats;
            }

            if line.notes.iter().any(|n| n.is_scorable()) && f64::from(line.end_beat()) <= beat {
                max += LINE_BONUS_POINTS;
            }
        }

        max
    }

    /// Whether every scorable beat of `line` has been sung correctly so far.
    pub fn is_line_perfect(&self, line: &LyricLine) -> bool {
        let mut beats = line.notes.iter().filter(|n| n.is_scorable()).flat_map(|n| n.start_beat..n.end_beat()).peekable();
        beats.peek().is_some() && beats.all(|beat| self.is_correct(beat))
    }

    /// Share of the phrase's points sung (0..1; golden weighs double, freestyle not at all) — USDX LinePerfection. 0 for
    /// a phrase without scorable notes.
    pub fn line_perfection(&self, line: &LyricLine) -> f64 {
        let points = |beats: fn(&Self, &Note) -> i32| {
            line.notes.iter().map(|n| points_per_beat(n.note_type) * beats(self, n)).sum::<i32>()
        };
        match points(|_, n| n.length_beats) {
            0 => 0.0,
            max => f64::from(points(Self::correct_beats)) / f64::from(max),
        }
    }

    /// Every beat of a scorable note sung correctly — USDX's perfect note (its stars).
    pub fn is_note_perfect(&self, note: &Note) -> bool {
        note.is_scorable() && note.length_beats > 0 && self.correct_beats(note) == note.length_beats
    }

    /// Correct beats recorded inside `note`.
    pub fn correct_beats(&self, note: &Note) -> i32 {
        (note.start_beat..note.end_beat()).filter(|&beat| self.is_correct(beat)).count() as i32
    }

    fn is_correct(&self, beat: i32) -> bool {
        self.correct_at_beat.get(&beat) == Some(&true)
    }

    /// - `sung_midi`: smoothed MIDI note from the mic pipeline, -1 = silence.
    /// - `eval_beat`: song beat the sample belongs to (already shifted back by the player's mic delay).
    pub fn evaluate(&mut self, sung_midi: f64, eval_beat: f64) -> PitchTick {
        let beat = eval_beat.floor() as i32;
        let silent = sung_midi < 0.0;

        let Some(&note) = self.note_at_beat.get(&beat) else {
            // Between notes: nothing to score, the joker survives (vibrato dips are within notes anyway).
            return PitchTick {
                player_id: self.player_id,
                beat: -1,
                midi_note: sung_midi,
                correct: false,
                is_first_in_note: false,
                note_type: NoteType::Normal,
                row_pitch: -1.0,
                score: self.score,
                max_score: self.max_score,
            };
        };

        let target_row = f64::from(note.us_pitch);
        let (correct, row_pitch) = match note.note_type {
            NoteType::Rap | NoteType::RapGolden => (!silent, target_row),
            NoteType::Freestyle => (true, target_row),
            NoteType::Normal | NoteType::Golden => {
                let correct = self.judge_pitch(sung_midi, note.us_pitch);
                let row = match (correct, silent) {
                    (true, _) => target_row,
                    (false, true) => -1.0,
                    (false, false) => pitch_matching::wrap_to_target_octave(sung_midi, note.us_pitch),
                };
                (correct, row)
            }
        };

        if !silent && note.note_type != NoteType::Freestyle {
            self.correct_at_beat.insert(beat, correct);
            self.score = self.compute_score();
        }

        PitchTick {
            player_id: self.player_id,
            beat: if silent { -1 } else { beat },
            midi_note: sung_midi,
            correct: correct && !silent,
            is_first_in_note: !silent && beat == note.start_beat,
            note_type: note.note_type,
            row_pitch,
            score: self.score,
            max_score: self.max_score,
        }
    }

    /// With the joker (TunePerfect): a correct beat banks one forgiven miss; silence clears it.
    fn judge_pitch(&mut self, sung_midi: f64, target_us_pitch: i32) -> bool {
        let hit = pitch_matching::matches(sung_midi, target_us_pitch, self.tolerance_semitones);
        let silent = sung_midi < 0.0;
        let forgiven = !hit && !silent && self.joker;
        self.joker = hit;
        hit || forgiven
    }

    fn compute_score(&self) -> i32 {
        let sung: i32 = self
            .track
            .all_notes()
            .filter(|n| n.is_scorable())
            .map(|n| points_per_beat(n.note_type) * self.correct_beats(n))
            .sum();
        let perfect_lines = self.track.lines.iter().filter(|l| self.is_line_perfect(l)).count();
        sung + LINE_BONUS_POINTS * perfect_lines as i32
    }

    /// The song was moved back: what was sung from `beat` on does not count any more.
    pub fn forget_from(&mut self, beat: i32) {
        self.correct_at_beat.retain(|&b, _| b < beat);
        self.joker = false;
        self.score = self.compute_score();
    }

    pub fn reset(&mut self) {
        self.correct_at_beat.clear();
        self.joker = false;
        self.score = 0;
    }
}
