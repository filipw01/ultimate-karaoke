use chrono::{DateTime, TimeDelta, Utc};

use super::singer;
use crate::assert_close;
use uk_core::history::{Performance, ScoreLines, ScorePoint, SingerResult};

/// `hours` after the first; of a song of 200 s.
fn song(hours: f64, title: &str, sung_sec: f64, singers: &[SingerResult]) -> Performance {
    let first: DateTime<Utc> = "2026-12-09T20:00:00Z".parse().unwrap();
    let at = first + TimeDelta::minutes((hours * 60.0).round() as i64);
    Performance { singers: singers.to_vec(), ..super::performance(title, at, sung_sec, 200.0) }
}

fn points(points: &[(usize, f64)]) -> Vec<ScorePoint> {
    points.iter().map(|&(song_index, share)| ScorePoint { song_index, share }).collect()
}

fn titles(lines: &ScoreLines) -> Vec<&str> {
    lines.songs.iter().map(|s| s.title.as_str()).collect()
}

fn names(lines: &ScoreLines) -> Vec<&str> {
    lines.people.iter().map(|p| p.display_name.as_str()).collect()
}

#[test]
fn of_one_point_per_person_and_play_in_the_order_sung() {
    let (anna, ben) = (Some("Anna"), Some("Ben"));
    let lines = ScoreLines::of(&[
        song(1.0, "Second", 200.0, &[singer(1, anna, 7000, 10000), singer(2, ben, 5000, 10000)]),
        song(0.0, "First", 200.0, &[singer(1, Some("ANNA"), 6000, 10000)]),
        song(2.0, "Stopped", 20.0, &[singer(2, ben, 9000, 10000)]), // not a play: no point, no x step
        song(3.0, "Nobody scored", 200.0, &[singer(1, None, 0, 0)]), // nothing to score: no x step
        song(4.0, "Third", 200.0, &[singer(2, ben, 8000, 10000)]),
    ]);

    assert_eq!(vec!["First", "Second", "Third"], titles(&lines));
    let [anna, ben] = &lines.people[..] else { panic!("two people") };
    assert_eq!(("ANNA", "Anna"), (anna.person_key.as_str(), anna.display_name.as_str()));
    assert_eq!(points(&[(0, 0.6), (1, 0.7)]), anna.points);
    assert_eq!(points(&[(1, 0.5), (2, 0.8)]), ben.points);
    assert_close(0.65, ben.average(), 6);
    assert_eq!((0.8, 0.8), (ben.best(), ben.latest()));
}

#[test]
fn of_a_player_who_never_sang_has_no_point_and_no_line() {
    let anna = |score| singer(1, Some("Anna"), score, 10000);
    let lines = ScoreLines::of(&[
        song(0.0, "1", 200.0, &[anna(6000), singer(2, Some("Ben"), 0, 10000)]),
        song(1.0, "2", 200.0, &[anna(0), singer(3, None, 0, 10000)]), // nobody sang: no song on the axis either
    ]);

    assert_eq!((vec!["1"], vec!["Anna"]), (titles(&lines), names(&lines)));
    assert_eq!(0.6, lines.people[0].average());
}

#[test]
fn of_most_songs_first_then_by_name() {
    let sung = |second| [singer(1, Some("Cleo"), 5000, 10000), singer(2, Some(second), 5000, 10000)];
    let lines = ScoreLines::of(&[song(0.0, "1", 200.0, &sung("ben")), song(1.0, "2", 200.0, &sung("Ann"))]);

    assert_eq!(vec!["Cleo", "Ann", "ben"], names(&lines));
}

#[test]
fn evenings_start_after_a_pause_of_six_hours_a_party_past_midnight_stays_one() {
    let sung = |hours| song(hours, "t", 200.0, &[singer(1, Some("Anna"), 5000, 10000)]);
    // 20:00, 00:30, the next day, the same evening
    let lines = ScoreLines::of(&[0.0, 4.5, 24.0, 29.9].map(sung));

    assert_eq!(vec![0, 2], lines.evenings());
    assert!(ScoreLines::of(&[]).evenings().is_empty());
}

#[test]
fn evenings_follow_the_sessions_and_old_hand_made_ones_keep_their_bounds() {
    let sung =
        |hours, session| Performance { session_id: session, ..song(hours, "t", 200.0, &[singer(1, Some("Anna"), 5000, 10000)]) };
    // A hand-made session with a long pause inside stays one evening; the next session is another, however close
    let lines = ScoreLines::of(&[sung(0.0, Some(1)), sung(8.0, Some(1)), sung(8.5, Some(2)), sung(9.0, None), sung(30.0, None)]);

    assert_eq!(vec![0, 2, 4], lines.evenings());
}
