use std::collections::HashMap;
use std::f64::consts::PI;

use crate::assert_close;
use uk_core::timing::SongTimeline;
use uk_core::timing::speed_round::{ramp_at, seconds_to_drop, speed_at, warning_at};

fn span(start_sec: f64, end_sec: f64) -> SongTimeline {
    SongTimeline { start_sec, end_sec }
}

/// Three ramps of 100 s; the speed drops back at 100 s and at 200 s.
fn five_minutes() -> SongTimeline {
    span(0.0, 300.0)
}

#[track_caller]
fn assert_within(tolerance: f64, expected: f64, actual: f64) {
    assert!((expected - actual).abs() <= tolerance, "expected {expected}, got {actual}");
}

#[test]
fn speed_at_song_start_is_the_slow_start() {
    assert_close(0.75, speed_at(five_minutes(), 0.0), 9);
}

#[test]
fn speed_at_song_end_is_the_peak() {
    assert_close(1.5, speed_at(five_minutes(), 300.0), 9);
}

#[test]
fn speed_at_ramp_boundary_drops_from_the_peak_back_to_the_start() {
    for drop_sec in [100.0, 200.0] {
        assert_close(1.5, speed_at(five_minutes(), drop_sec - 0.001), 3);
        assert_close(0.75, speed_at(five_minutes(), drop_sec), 9);
    }
}

/// 0.75 + 0.75 × 0.5³: half the ramp gains only an eighth of the rise (a straight line would be at 1.125×).
#[test]
fn speed_at_halfway_through_a_ramp_is_cubic_ease_in() {
    assert_close(0.84375, speed_at(five_minutes(), 50.0), 9);
}

/// The last ramp (200–300 s) in quarters: slowly at first, faster and faster towards its end.
#[test]
fn speed_at_equal_steps_through_a_ramp_each_gains_more_than_the_one_before() {
    let speeds = [200.0, 225.0, 250.0, 275.0, 300.0].map(|sec| speed_at(five_minutes(), sec));

    for s in speeds.windows(3) {
        assert!(s[2] - s[1] > s[1] - s[0], "{speeds:?}");
    }
}

#[test]
fn speed_at_every_ramp_follows_the_same_curve() {
    for sec in (0..14).map(|i| f64::from(i) * 7.3) {
        assert_close(speed_at(five_minutes(), sec), speed_at(five_minutes(), sec + 100.0), 9);
        assert_close(speed_at(five_minutes(), sec), speed_at(five_minutes(), sec + 200.0), 9);
    }
}

#[test]
fn speed_at_any_position_stays_between_the_start_and_the_peak() {
    for sec in (0..865).map(|i| -10.0 + f64::from(i) * 0.37) {
        assert!((0.75..=1.5).contains(&speed_at(five_minutes(), sec)), "{sec}");
    }
}

/// `#START` at 30 s, end at 330 s: the ramps run 30–130, 130–230 and 230–330 s.
#[test]
fn speed_at_song_with_start_ramps_across_its_playing_span() {
    let from_thirty = span(30.0, 330.0);

    assert_close(0.75, speed_at(from_thirty, 30.0), 9);
    assert_close(0.84375, speed_at(from_thirty, 80.0), 9);
    assert_close(0.75, speed_at(from_thirty, 130.0), 9);
    assert_close(1.5, speed_at(from_thirty, 330.0), 9);
}

#[test]
fn ramp_at_splits_the_playing_span_in_three() {
    for (sec, ramp) in [(-5.0, 0), (0.0, 0), (99.9, 0), (100.0, 1), (250.0, 2), (300.0, 2), (400.0, 2)] {
        assert_eq!(ramp, ramp_at(five_minutes(), sec), "{sec}");
    }
}

/// ∫₀¹ dp / (0.75 (1 + p³)) = (ln 2 / 3 + π / (3√3)) / 0.75: the 100 s ramp lasts ≈ 111.4 real seconds.
#[test]
fn seconds_to_drop_ramp_start_is_the_whole_ramp_as_the_singers_live_it() {
    let expected = 100.0 * (2f64.ln() / 3.0 + PI / (3.0 * 3f64.sqrt())) / 0.75;

    assert_within(0.001, expected, seconds_to_drop(five_minutes(), 0.0).unwrap());
    assert_within(0.001, expected, seconds_to_drop(five_minutes(), 100.0).unwrap());
}

/// The last ramp ends with the song: nothing drops, so there is nothing to count down.
#[test]
fn seconds_to_drop_last_ramp_is_none() {
    assert_eq!(None, seconds_to_drop(five_minutes(), 200.0));
    assert_eq!(None, seconds_to_drop(five_minutes(), 299.5));
}

#[test]
fn warning_at_last_seconds_of_the_song_shows_nothing() {
    for sec in (0..=50).map(|i| 295.0 + f64::from(i) * 0.1) {
        assert_eq!(0, warning_at(five_minutes(), sec), "{sec}");
    }
}

/// A long song is at ≈ 1.5× before a drop: 3 real seconds cover ≈ 4.5 s of the song, so the 3 shows ≈ 4.5 s of song time
/// before the drop at 600 s — at 1× it would show 3 s before.
#[test]
fn warning_at_near_the_peak_counts_real_seconds_not_song_seconds() {
    let thirty_minutes = span(0.0, 1800.0);

    for (before_sec, number) in [(4.6, 0), (4.4, 3), (3.2, 3), (2.8, 2), (1.0, 1), (0.0, 0)] {
        assert_eq!(number, warning_at(thirty_minutes, 600.0 - before_sec), "{before_sec}");
    }
}

/// From ramps of 10 s, still below 1× three seconds before a drop, to ramps of 10 minutes, ≈ 1.5× all through the
/// countdown. Played as it happens: every real millisecond the song moves on by the speed of that moment.
#[test]
fn warning_at_played_in_real_time_each_number_shows_for_one_second() {
    for length_sec in [30.0, 60.0, 300.0, 1800.0] {
        const STEP_SEC: f64 = 0.001;
        let timeline = span(0.0, length_sec);
        let drop_sec = length_sec / 3.0;
        let (mut song_sec, mut real_sec, mut shown) = (drop_sec - 10.0, 0.0, 0);
        let mut shown_at_sec = HashMap::new();
        while song_sec < drop_sec {
            let warning = warning_at(timeline, song_sec);
            if warning != shown {
                shown_at_sec.insert(warning, real_sec);
                shown = warning;
            }

            song_sec += speed_at(timeline, song_sec) * STEP_SEC;
            real_sec += STEP_SEC;
        }

        // The loop ended at the drop.
        for number in [3, 2, 1] {
            assert_within(0.01, real_sec - f64::from(number), shown_at_sec[&number]);
        }
        assert_eq!(1, shown);
    }
}

/// Skipping ahead needs no history: from the middle of a ramp into its last seconds, then past the drop.
#[test]
fn warning_at_jump_ahead_is_right_at_once() {
    assert_eq!(0, warning_at(five_minutes(), 50.0));
    // 2 s of song left at ≈ 1.46–1.5× ≈ 1.35 real seconds.
    assert_eq!(2, warning_at(five_minutes(), 98.0));
    assert_eq!(0, warning_at(five_minutes(), 101.0));
    assert_close(0.75, speed_at(five_minutes(), 101.0), 3);
}

#[test]
fn zero_length_span_neither_ramps_nor_warns() {
    let empty = span(10.0, 10.0);

    assert_close(0.75, speed_at(empty, 10.0), 9);
    assert_eq!(None, seconds_to_drop(empty, 10.0));
    assert_eq!(0, warning_at(empty, 10.0));
}
