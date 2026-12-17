use chrono::{DateTime, TimeDelta, Utc};

use super::singer;
use uk_core::history::{Performance, ScoreTrend};

/// Of a song of 200 s. Everyone could have 10,000 points.
fn song(hour: i64, sung_sec: f64, session_id: Option<i64>, singers: &[(&str, i32)]) -> Performance {
    let first: DateTime<Utc> = "2026-12-09T20:00:00Z".parse().unwrap();
    let singers = (1..).zip(singers).map(|(id, &(name, score))| singer(id, Some(name), score, 10000));
    Performance {
        id: hour,
        session_id,
        singers: singers.collect(),
        ..super::performance("t", first + TimeDelta::hours(hour), sung_sec, 200.0)
    }
}

/// The first singer of the last song.
fn trend(history: &[Performance]) -> ScoreTrend {
    let sung = history.last().unwrap();
    ScoreTrend::of(history, sung, &sung.singers[0])
}

#[test]
fn ends_with_the_song_just_sung_across_sessions_only_their_own() {
    let trend = trend(&[
        song(0, 200.0, Some(1), &[("Anna", 4000)]),
        song(1, 200.0, Some(1), &[("Ben", 9000)]),
        song(30, 200.0, Some(2), &[("Ben", 8000), ("anna", 5000)]),
        song(31, 200.0, None, &[("Anna", 6000)]),
    ]);

    assert_eq!(ScoreTrend { shares: vec![0.4, 0.5, 0.6], ends_with_this_song: true }, trend);
}

#[test]
fn the_same_song_again_is_another_point() {
    let history = [song(0, 200.0, Some(1), &[("Anna", 4000)]), song(1, 200.0, Some(1), &[("Anna", 7000)])];
    assert_eq!(vec![0.4, 0.7], trend(&history).shares);
}

#[test]
fn at_most_ten_songs_the_latest() {
    let history: Vec<_> = (0..14).map(|i| song(i, 200.0, Some(1), &[("Anna", i as i32 * 500 + 500)])).collect();

    let shares = trend(&history).shares;

    assert_eq!((ScoreTrend::MAX_SONGS, Some(&0.7)), (shares.len(), shares.last()));
}

#[test]
fn first_counted_song_one_point() {
    let history = [song(0, 20.0, Some(1), &[("Anna", 900)]), song(1, 200.0, Some(1), &[("Anna", 4400)])];
    assert_eq!(ScoreTrend { shares: vec![0.44], ends_with_this_song: true }, trend(&history));
}

#[test]
fn sung_under_half_or_not_at_all_only_the_earlier_songs() {
    let before = || song(0, 200.0, Some(1), &[("Anna", 4000)]);
    let only_before = ScoreTrend { shares: vec![0.4], ends_with_this_song: false };

    assert_eq!(only_before, trend(&[before(), song(1, 50.0, Some(1), &[("Anna", 9000)])])); // stopped
    assert_eq!(only_before, trend(&[before(), song(1, 200.0, Some(1), &[("Anna", 0)])])); // silent
    assert!(trend(&[song(0, 50.0, Some(1), &[("Anna", 9000)])]).shares.is_empty());
}
