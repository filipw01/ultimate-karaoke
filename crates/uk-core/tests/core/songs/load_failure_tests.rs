use chrono::{DateTime, TimeDelta, Utc};
use uk_core::songs::{LoadFailure, Song, UsdbCatalogEntry};

fn t1() -> DateTime<Utc> {
    "2026-10-06T18:00:00Z".parse().unwrap()
}

fn local() -> Song {
    Song { id: "a::x".into(), source_id: "a".into(), txt_path: Some("/s/a.txt".into()), ..Song::default() }
}

fn usdb(usdb_mtime: i64) -> Song {
    UsdbCatalogEntry { song_id: 42, usdb_mtime, ..Default::default() }.to_song()
}

fn no_file(_: &str) -> Option<DateTime<Utc>> {
    None
}

#[test]
fn usdb_fingerprint_is_the_change_time() {
    assert_eq!("usdb:1700000000", LoadFailure::fingerprint_of(&usdb(1_700_000_000), no_file));
}

#[test]
fn local_fingerprint_is_the_txt_modification_time() {
    // .NET's ticks of 2026-10-06 18:00 UTC, as they are in Ultrastar DJ's database.
    assert_eq!("txt:639269064000000000", LoadFailure::fingerprint_of(&local(), |_| Some(t1())));
    assert_eq!("txt:missing", LoadFailure::fingerprint_of(&local(), no_file));
}

#[test]
fn fixed_on_usdb_no_longer_applies() {
    let f = LoadFailure {
        song_id: "usdb::42".into(),
        reason: "no YouTube link".into(),
        at_utc: t1(),
        fingerprint: LoadFailure::fingerprint_of(&usdb(100), no_file),
    };

    assert!(f.applies_to(&usdb(100), no_file));
    assert!(!f.applies_to(&usdb(200), no_file));
}

#[test]
fn edited_locally_no_longer_applies() {
    let f = LoadFailure {
        song_id: "a::x".into(),
        reason: "no notes".into(),
        at_utc: t1(),
        fingerprint: LoadFailure::fingerprint_of(&local(), |_| Some(t1())),
    };

    assert!(f.applies_to(&local(), |_| Some(t1())));
    assert!(!f.applies_to(&local(), |_| Some(t1() + TimeDelta::minutes(5))));
}
