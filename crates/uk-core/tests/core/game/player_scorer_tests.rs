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

// ── Skipping ahead: the host jumped over a stretch of the song ──

/// Line 1 sung perfectly, then a jump from beat 8.5 to 14 over all of line 2: full marks, not 2200 of 3400.
#[test]
fn skip_a_whole_phrase_is_left_out_of_the_maximum() {
    let mut s = scorer();
    sing(&mut s, 0, 4, 60.0);
    sing(&mut s, 4, 8, 62.0);
    s.skip(8.5, 14.0);

    assert_eq!(2200, s.max_score());
    assert_eq!(s.max_score(), s.score());
}

/// Jump from beat 2.5 to 9: beat 2 was being sung (counts), beats 3–7 are gone, so line 1 has no bonus.
#[test]
fn skip_cut_phrase_keeps_its_sung_notes_but_loses_its_bonus() {
    let mut s = scorer();
    sing(&mut s, 0, 3, 60.0);
    s.skip(2.5, 9.0);
    sing(&mut s, 10, 12, 50.0);

    assert_eq!(300 + 200 + 1000, s.max_score());
    assert_eq!(s.max_score(), s.score());
    assert!(s.is_cut(&track().lines[0]));
    assert!(!s.is_cut(&track().lines[1]));
}

/// Right after the jump the mic still delivers what was sung before it: inside the stretch it counts for nothing (no
/// score, no fill) — also in the beat the jump lands in, until the target.
#[test]
fn skip_the_mics_last_notes_from_before_the_jump_are_not_scored() {
    let mut s = hard_scorer();
    s.skip(1.0, 4.5);

    let stale = s.evaluate(62.0, 4.2);
    let heard = s.evaluate(62.0, 4.7);

    assert_eq!(-1, stale.beat);
    assert_eq!(4, heard.beat);
    assert_eq!(200, s.score());
}

/// A beat may be scored just before the jump is known: it must not stay in the score.
#[test]
fn skip_a_beat_recorded_inside_the_stretch_does_not_count() {
    let mut s = hard_scorer();
    s.evaluate(62.0, 5.5);
    s.skip(2.5, 9.0);
    s.evaluate(-1.0, 9.5);

    assert_eq!(0, s.score());
}

/// A correct beat before the jump does not forgive a miss after it.
#[test]
fn skip_clears_the_joker() {
    let mut s = hard_scorer();
    s.evaluate(60.0, 0.5);
    s.skip(1.0, 2.0);

    assert!(!s.evaluate(65.0, 2.5).correct);
}

#[test]
fn skip_over_a_gap_changes_nothing() {
    let mut s = scorer();
    s.skip(8.2, 9.9);
    s.skip(-20.0, -1.0);

    assert_eq!(3400, s.max_score());
    assert!(!s.has_skipped_notes());
    assert!(!s.is_cut(&track().lines[0]));
}

/// Freestyle beats carry no points: jumping over them changes neither the maximum nor the bonus.
#[test]
fn skip_only_freestyle_cuts_nothing() {
    let mut s = scorer();
    s.skip(12.0, 14.0);

    assert_eq!(3400, s.max_score());
    assert!(!s.is_cut(&track().lines[1]));
    assert!(!s.has_skipped_notes());
}

#[test]
fn skip_several_jumps_add_up() {
    let mut s = scorer();
    s.skip(1.0, 3.0); // beats 1, 2
    s.skip(10.0, 12.0); // the rap note

    assert!(s.has_skipped_notes());
    assert_eq!(400 - 200 + 800, s.max_score()); // line 1 without beats 1–2 and its bonus; line 2 has nothing left
}

#[test]
fn skip_max_score_until_counts_only_what_was_in_reach() {
    let mut s = scorer();
    s.skip(2.5, 9.0);

    assert_eq!(200, s.max_score_until(2.0)); // beats 0, 1
    assert_eq!(300, s.max_score_until(9.5)); // beats 0–2; line 1 was cut, so no bonus
    assert_eq!(300 + 100, s.max_score_until(11.0)); // one rap beat
    assert_eq!(300 + 200 + 1000, s.max_score_until(100.0)); // the end: the maximum of what was in reach
}

#[test]
fn reset_forgets_the_jumps() {
    let mut s = scorer();
    s.skip(2.5, 9.0);
    s.reset();

    assert_eq!(3400, s.max_score());
    assert!(!s.is_cut(&track().lines[0]));
}

#[test]
fn results_count_complete_notes_and_rate_the_best_finished_line() {
    let mut s = scorer();
    sing(&mut s, 0, 4, 60.0);
    sing(&mut s, 4, 7, 62.0);
    sing(&mut s, 10, 12, 50.0);
    let early = s.result_until(7.9);
    assert_eq!(early.notes_hit_percent, Some(100));
    assert_eq!((early.golden_hit, early.golden_total, early.best_line), (0, 0, None));
    let result = s.result_until(14.0);
    assert_eq!(result.notes_hit_percent, Some(67), "freestyle is not a fourth note");
    assert_eq!((result.golden_hit, result.golden_total), (0, 1));
    assert_eq!((result.best_line, result.best_line_rating), (Some(2), Some(8)));
    sing(&mut s, 7, 8, 62.0);
    let full = s.result_until(14.0);
    assert_eq!((full.golden_hit, full.golden_total, full.best_line), (1, 1, Some(1)), "first of two perfect lines");
}

#[test]
fn skipped_notes_and_cut_lines_are_out_of_the_result() {
    let mut s = scorer();
    assert_eq!(s.result_until(0.0).notes_hit_percent, None);
    s.skip(1.0, 3.0);
    sing(&mut s, 4, 8, 62.0);
    let result = s.result_until(8.0);
    assert_eq!(result.notes_hit_percent, Some(100));
    assert_eq!((result.golden_hit, result.golden_total, result.best_line), (1, 1, None));
}

#[test]
fn golden_rap_and_regular_notes_have_equal_weight_in_notes_hit() {
    let line = LyricLine::new(0, vec![Note::new(NoteType::RapGolden, 0, 2, 0, "a"), Note::new(NoteType::Normal, 2, 2, 0, "b")]);
    let mut s = PlayerScorer::new(1, NoteTrack::new(0, vec![line]), Difficulty::Medium);
    sing(&mut s, 0, 2, 50.0);
    let result = s.result_until(4.0);
    assert_eq!(result.notes_hit_percent, Some(50));
    assert_eq!((result.golden_hit, result.golden_total), (1, 1));
    assert_eq!(result.best_line_rating, Some(5), "the phrase still weighs golden beats twice");
}
