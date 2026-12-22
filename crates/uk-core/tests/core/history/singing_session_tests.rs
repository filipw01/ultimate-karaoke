//! The owner's rule (2026-12-19): an evening is over when no song has been sung for six hours.

use chrono::{DateTime, TimeDelta, Utc};

use uk_core::history::SingingSession;

fn at(minutes: i64) -> DateTime<Utc> {
    "2026-12-19T20:00:00Z".parse::<DateTime<Utc>>().unwrap() + TimeDelta::minutes(minutes)
}

fn tonight() -> SingingSession {
    SingingSession { id: 1, name: None, started_at_utc: at(0), ended_at_utc: None }
}

#[test]
fn an_evening_is_over_after_six_hours_without_a_song_counted_from_the_end_of_the_last() {
    // A song from 20:00 for 200 s: it ended at 20:03:20
    let song = super::performance("Waterloo", at(0), 200.0, 200.0);
    let last = tonight().last_sung([&song]);
    assert_eq!(at(0) + TimeDelta::seconds(200), last);

    assert!(!tonight().is_over_at(last, last + TimeDelta::minutes(5 * 60 + 59)), "5 h 59 min: the same evening");
    assert!(tonight().is_over_at(last, last + TimeDelta::minutes(6 * 60 + 1)), "6 h 1 min: a new one");
    assert!(tonight().is_over_at(last, last + SingingSession::EVENING_IDLE), "6 h exactly: over");
}

#[test]
fn midnight_ends_nothing_and_an_evening_without_songs_counts_from_its_start() {
    // 23:30, then 01:15: past midnight, one evening
    let late = super::performance("Late", at(210), 180.0, 180.0);
    let last = tonight().last_sung([&late]);
    assert!(!tonight().is_over_at(last, at(315)));

    assert_eq!(at(0), tonight().last_sung([]));
    assert!(tonight().is_over_at(at(0), at(6 * 60)));
    let ended = SingingSession { ended_at_utc: Some(at(5)), ..tonight() };
    assert!(!ended.is_over_at(at(0), at(24 * 60)), "an ended one is not ended again");
}

#[test]
fn names_without_a_session_go_stale_by_the_same_rule() {
    assert!(!SingingSession::is_idle(at(0), at(5 * 60 + 59)));
    assert!(SingingSession::is_idle(at(0), at(6 * 60)));
}
