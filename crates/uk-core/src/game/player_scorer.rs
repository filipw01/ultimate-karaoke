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
    full_max_score: i32,
    max_score: i32,
    score: i32,
    /// Beats with a sung sample, and whether it was right.
    correct_at_beat: HashMap<i32, bool>,
    note_at_beat: HashMap<i32, SungNote>,
    joker: bool,
    /// Stretches of sung beats the host jumped over, each up to its second beat (exclusive).
    skipped: Vec<(f64, f64)>,
}

/// What judging a beat needs to know of its note.
#[derive(Debug, Clone, Copy)]
struct SungNote {
    note_type: NoteType,
    start_beat: i32,
    us_pitch: i32,
}

/// Whole notes and phrases completed by this singer at the result screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoteResult {
    pub notes_hit_percent: Option<u32>,
    pub golden_hit: usize,
    pub golden_total: usize,
    /// One-based in this voice's track.
    pub best_line: Option<usize>,
    pub best_line_rating: Option<i32>,
}

impl PlayerScorer {
    /// A hit is a perfect note, as for the stars during play. A jump or an early stop cannot cost a hit.
    /// Rank completed lines by their unrounded weighted share, keeping the earliest tie.
    pub fn result_until(&self, beat: f64) -> NoteResult {
        let mut result = NoteResult::default();
        let (mut hit, mut total) = (0_u32, 0_u32);
        let mut best = None;
        for (index, line) in self.track.lines.iter().enumerate() {
            let before = total;
            for note in &line.notes {
                if !note.is_scorable()
                    || note.length_beats <= 0
                    || f64::from(note.end_beat()) > beat
                    || (note.start_beat..note.end_beat()).any(|b| self.is_skipped(b))
                {
                    continue;
                }
                let perfect = self.is_note_perfect(note);
                total += 1;
                hit += u32::from(perfect);
                if note.is_golden() {
                    result.golden_total += 1;
                    result.golden_hit += usize::from(perfect);
                }
            }
            if total > before && f64::from(line.end_beat()) <= beat && !self.is_cut(line) {
                let share = self.line_perfection(line);
                if best.is_none_or(|old| share > old) {
                    best = Some(share);
                    result.best_line = Some(index + 1);
                    result.best_line_rating = Some(super::phrase_rating::rate(share));
                }
            }
        }
        result.notes_hit_percent = (total > 0).then(|| (100.0 * f64::from(hit) / f64::from(total)).round() as u32);
        result
    }

    pub fn new(player_id: i32, track: NoteTrack, difficulty: Difficulty) -> Self {
        let note_at_beat = track
            .all_notes()
            .flat_map(|n| {
                let note = SungNote { note_type: n.note_type, start_beat: n.start_beat, us_pitch: n.us_pitch };
                (n.start_beat..n.end_beat()).map(move |beat| (beat, note))
            })
            .collect();
        let full_max_score = max_score(&track);
        Self {
            player_id,
            tolerance_semitones: difficulty.tolerance_semitones(),
            full_max_score,
            max_score: full_max_score,
            score: 0,
            correct_at_beat: HashMap::new(),
            note_at_beat,
            joker: false,
            skipped: Vec::new(),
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

    /// The most this player can score in the song: all of it, less what the host jumped over ([`skip`](Self::skip)).
    pub fn max_score(&self) -> i32 {
        self.max_score
    }

    /// The mic carried a voice during at least one sung beat, right or wrong.
    pub fn has_sung(&self) -> bool {
        !self.correct_at_beat.is_empty()
    }

    /// The host jumped over at least one scorable beat of this player's notes.
    pub fn has_skipped_notes(&self) -> bool {
        self.max_score < self.full_max_score
    }

    /// The most this player could have scored up to `beat` (exclusive): every scorable beat before it, plus the bonus of
    /// every line that ended by then. At or past the last note: [`max_score`](Self::max_score). The score screen shows
    /// the score as a share of this, so stopping early does not look like a bad performance. Beats the host jumped over were
    /// never in reach: they and the bonus of a phrase they cut are left out.
    pub fn max_score_until(&self, beat: f64) -> i32 {
        let whole_beat = beat.floor() as i32;
        let mut max = 0;
        for line in &self.track.lines {
            for n in line.notes.iter().filter(|n| n.is_scorable()) {
                let in_reach = (n.start_beat..n.end_beat().min(whole_beat)).filter(|&b| !self.is_skipped(b)).count();
                max += points_per_beat(n.note_type) * in_reach as i32;
            }

            if line.notes.iter().any(Note::is_scorable) && !self.is_cut(line) && f64::from(line.end_beat()) <= beat {
                max += LINE_BONUS_POINTS;
            }
        }

        max
    }

    /// The host jumped ahead: this player's sung beats from `from_beat` (as far as their mic had been scored) up to `to_beat`
    /// (where singing along can start again) are out of reach. A beat wholly inside counts neither in the score nor in the
    /// maximum, a phrase with such a beat gets no bonus ([`is_cut`](Self::is_cut)), and what the mic delivers for the
    /// stretch — still the singing from before the jump — is not scored. No forgiven miss carries over.
    pub fn skip(&mut self, from_beat: f64, to_beat: f64) {
        if to_beat > from_beat {
            self.skipped.push((from_beat, to_beat));
            self.joker = false;
            self.max_score = self.max_score_until(f64::INFINITY);
            self.score = self.compute_score();
        }
    }

    /// The host jumped over a scorable beat of this phrase: it gets no bonus and no rating.
    pub fn is_cut(&self, line: &LyricLine) -> bool {
        !self.skipped.is_empty() && scorable_beats(line).any(|beat| self.is_skipped(beat))
    }

    /// A whole beat inside a stretch: out of reach. A beat the jump started or landed in was partly sung — it counts.
    fn is_skipped(&self, beat: i32) -> bool {
        let beat = f64::from(beat);
        self.skipped.iter().any(|&(from, to)| from <= beat && beat + 1.0 <= to)
    }

    /// Whether every scorable beat of `line` has been sung correctly so far.
    pub fn is_line_perfect(&self, line: &LyricLine) -> bool {
        let mut beats = scorable_beats(line).peekable();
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

        // Inside a jumped-over stretch the mic still delivers the singing from before the jump: a gap, not a note.
        let is_stale = self.skipped.iter().any(|&(from, to)| (from..to).contains(&eval_beat));
        let Some(&note) = self.note_at_beat.get(&beat).filter(|_| !is_stale) else {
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
        // A beat scored just before the jump was known does not stay in the score.
        let in_reach = |n: &Note| (n.start_beat..n.end_beat()).filter(|&b| self.is_correct(b) && !self.is_skipped(b)).count();
        let sung: i32 = self.track.all_notes().map(|n| points_per_beat(n.note_type) * in_reach(n) as i32).sum();
        let perfect_lines = self.track.lines.iter().filter(|l| self.is_line_perfect(l) && !self.is_cut(l)).count();
        sung + LINE_BONUS_POINTS * perfect_lines as i32
    }

    /// Starts over: nothing sung, nothing skipped.
    pub fn reset(&mut self) {
        self.correct_at_beat.clear();
        self.joker = false;
        self.score = 0;
        self.skipped.clear();
        self.max_score = self.full_max_score;
    }
}

fn scorable_beats(line: &LyricLine) -> impl Iterator<Item = i32> {
    line.notes.iter().filter(|n| n.is_scorable()).flat_map(|n| n.start_beat..n.end_beat())
}
