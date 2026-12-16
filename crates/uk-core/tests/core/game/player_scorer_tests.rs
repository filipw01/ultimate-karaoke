use crate::assert_close;
use uk_core::game::{Difficulty, PlayerScorer};
use uk_core::songs::{LyricLine, Note, NoteTrack, NoteType};

/// Line 1: normal 0–3 (pitch 0), golden 4–7 (pitch 2). Line 2: rap 10–11, freestyle 12–13.
fn track() -> NoteTrack {
    NoteTrack::new(
        0,
        vec![
            LyricLine::new(0, vec![Note::new(NoteType::Normal, 0, 4, 0, "a"), Note::new(NoteType::Golden, 4, 4, 2, "b")]),
            LyricLine::new(10, vec![Note::new(NoteType::Rap, 10, 2, 0, "c"), Note::new(NoteType::Freestyle, 12, 2, 0, "d")]),
        ],
    )
}

fn scorer() -> PlayerScorer {
    PlayerScorer::new(1, track(), Difficulty::Medium)
}

fn hard_scorer() -> PlayerScorer {
    PlayerScorer::new(1, track(), Difficulty::Hard)
}

/// Evaluates `midi` once per beat in [from, to).
fn sing(s: &mut PlayerScorer, from: i32, to: i32, midi: f64) {
    for beat in from..to {
        s.evaluate(midi, f64::from(beat) + 0.5);
    }
}

#[test]
fn max_score_counts_golden_twice_and_one_bonus_per_scorable_line() {
    // 4×100 + 4×200 + bonus 1000 | 2×100 + bonus 1000 (freestyle = 0)
    assert_eq!(2200 + 1200, scorer().max_score());
}

#[test]
fn perfect_run_reaches_max_score() {
    let mut s = scorer();
    sing(&mut s, 0, 4, 60.0); // C4 vs pitch 0
    sing(&mut s, 4, 8, 62.0); // D4 vs pitch 2
    sing(&mut s, 10, 12, 50.0); // rap: any sound
    sing(&mut s, 12, 14, -1.0); // freestyle: silence fine

    assert_eq!(s.max_score(), s.score());
}

#[test]
fn octave_off_still_scores() {
    let mut s = scorer();
    sing(&mut s, 0, 4, 72.0);

    assert_eq!(400, s.score());
}

#[test]
fn wrong_pitch_scores_nothing_and_tick_reports_wrapped_row() {
    let mut s = hard_scorer();

    let t = s.evaluate(60.0 + 5.0, 0.5);

    assert!(!t.correct);
    assert_eq!(0, s.score());
    assert_eq!(5.0, t.row_pitch);
    assert_eq!(0, t.beat);
    assert!(t.is_first_in_note);
}

#[test]
fn joker_forgives_one_miss_after_a_correct_beat() {
    let mut s = hard_scorer();
    s.evaluate(60.0, 0.5); // correct → banks joker
    let miss1 = s.evaluate(65.0, 1.5); // wrong → joker spent, counted correct
    let miss2 = s.evaluate(65.0, 2.5); // wrong → genuine miss

    assert!(miss1.correct);
    assert!(!miss2.correct);
    assert_eq!(200, s.score());
}

#[test]
fn silence_clears_joker_and_records_nothing() {
    let mut s = hard_scorer();
    s.evaluate(60.0, 0.5);
    let silent = s.evaluate(-1.0, 1.5);
    let miss = s.evaluate(65.0, 2.5);

    assert_eq!(-1, silent.beat);
    assert!(!miss.correct);
    assert_eq!(100, s.score());
}

#[test]
fn last_tick_per_beat_wins() {
    let mut s = hard_scorer();
    s.evaluate(60.0, 0.2);
    s.evaluate(60.0, 0.5);
    s.evaluate(-1.0, 0.9); // silence does not overwrite
    assert_eq!(100, s.score());

    let mut s2 = hard_scorer();
    s2.evaluate(65.0, 0.2); // wrong (no joker yet)
    s2.evaluate(60.0, 0.8); // corrected within the same beat
    assert_eq!(100, s2.score());
}

#[test]
fn between_notes_is_not_scored() {
    let mut s = scorer();
    let t = s.evaluate(60.0, 8.5);

    assert_eq!(-1, t.beat);
    assert_eq!(0, s.score());
}

#[test]
fn line_bonus_only_when_every_scorable_beat_is_correct() {
    let mut s = scorer();
    sing(&mut s, 0, 4, 60.0);
    sing(&mut s, 4, 7, 62.0);
    assert_eq!(400 + 600, s.score());
    assert!(!s.is_line_perfect(&track().lines[0]));

    s.evaluate(62.0, 7.5);
    assert_eq!(400 + 800 + 1000, s.score());
    assert!(s.is_line_perfect(&track().lines[0]));
}

#[test]
fn line_perfection_weighs_golden_double() {
    let mut s = scorer();
    sing(&mut s, 0, 4, 60.0); // normal right: 400 of 1200

    assert_close(400.0 / 1200.0, s.line_perfection(&track().lines[0]), 6);
    sing(&mut s, 4, 8, 62.0); // golden right too
    assert_close(1.0, s.line_perfection(&track().lines[0]), 6);
}

#[test]
fn line_perfection_ignores_freestyle() {
    let mut s = scorer();
    sing(&mut s, 10, 12, 50.0); // rap voiced, freestyle silent

    assert_close(1.0, s.line_perfection(&track().lines[1]), 6);
}

#[test]
fn note_perfect_needs_every_beat() {
    let mut s = scorer();
    let normal = &track().lines[0].notes[0];
    sing(&mut s, 0, 3, 60.0);
    assert!(!s.is_note_perfect(normal));

    sing(&mut s, 3, 4, 60.0);
    assert!(s.is_note_perfect(normal));
    assert!(!s.is_note_perfect(&track().lines[1].notes[1])); // freestyle never
}

#[test]
fn max_score_until_counts_beats_and_finished_lines() {
    for (beat, expected) in [
        (0.0, 0),
        (2.0, 200),              // 2 normal beats
        (6.0, 400 + 400),        // normal 4 + golden 2 × 200
        (8.0, 400 + 800 + 1000), // line 1 complete: its bonus counts
        (11.0, 2200 + 100),      // 1 rap beat
        (100.0, 2200 + 1200),    // past the end: the full maximum (freestyle adds nothing)
    ] {
        assert_eq!(expected, scorer().max_score_until(beat), "beat {beat}");
    }
}

#[test]
fn max_score_until_the_end_is_the_max_score() {
    let s = scorer();

    assert_eq!(s.max_score(), s.max_score_until(1000.0));
}

#[test]
fn deterministic_same_input_same_score() {
    let run = || {
        let mut s = scorer();
        for (i, midi) in [60.0, 61.0, -1.0, 72.0, 62.0, 65.0, 62.0, 62.0, 50.0, 50.0].into_iter().enumerate() {
            s.evaluate(midi, i as f64 + 0.5);
        }

        s.score()
    };

    assert_eq!(run(), run());
}

#[test]
fn reset_clears_score_and_joker() {
    let mut s = hard_scorer();
    s.evaluate(60.0, 0.5);
    s.reset();

    assert_eq!(0, s.score());
    assert!(!s.evaluate(65.0, 1.5).correct);
}
