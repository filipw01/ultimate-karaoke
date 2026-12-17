use chrono::{DateTime, TimeDelta, Utc};

use uk_core::history::PerformanceTracker;
use uk_core::playback::PlaybackState::{self, Countdown, Loaded, Paused, Playing, Score};

/// One state a minute; the minute in which a performance that completes began.
fn run(states: &[PlaybackState]) -> Vec<Option<i64>> {
    let t0: DateTime<Utc> = "2026-12-09T20:00:00Z".parse().unwrap();
    let mut tracker = PerformanceTracker::default();
    let next = |(minute, &state)| Some((tracker.next(state, t0 + TimeDelta::minutes(minute))? - t0).num_minutes());
    (0..).zip(states).map(next).collect()
}

#[test]
fn played_to_the_score_screen_one_performance_from_the_first_play() {
    let states = [Loaded, Countdown, Playing, Paused, Playing, Score];
    assert_eq!(vec![None, None, None, None, None, Some(2)], run(&states));
}

#[test]
fn stopped_during_the_countdown_sang_nothing() {
    assert_eq!(vec![None; 3], run(&[Loaded, Countdown, Score]));
}

#[test]
fn sung_again_from_the_score_screen_a_second_performance() {
    let states = [Countdown, Playing, Score, Countdown, Playing, Score];
    assert_eq!(vec![None, None, Some(1), None, None, Some(4)], run(&states));
}

#[test]
fn score_screen_twice_counts_once() {
    assert_eq!(vec![None, Some(0), None], run(&[Playing, Score, Score]));
}
