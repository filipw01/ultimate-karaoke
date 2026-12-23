//! C#: `SqliteSingingHistoryStoreTests.cs`.

use std::path::Path;

use chrono::{DateTime, TimeDelta, Utc};
use uk_core::game::{Difficulty, duet_voices::BOTH_VOICES};
use uk_core::history::{Performance, SingerResult, SingingHistoryStore, SingingSession};
use uk_core::songs::{LoadFailure, LoadFailureStore, Song, SongRepository};
use uk_store::{SqliteLoadFailureStore, SqliteSingingHistoryStore, SqliteSongRepository};

use crate::{open, temp_dir};

fn at() -> DateTime<Utc> {
    "2026-12-09T20:15:30Z".parse().unwrap()
}

fn store(db: &Path) -> SqliteSingingHistoryStore {
    SqliteSingingHistoryStore::new(open(db))
}

fn singer(player_id: i32, name: Option<&str>, score: i32) -> SingerResult {
    SingerResult {
        player_id,
        name: name.map(str::to_owned),
        voice: 0,
        score,
        max_score: 9800,
        possible_score: 9800,
        difficulty: None,
        sang: None,
        mic_name: None,
    }
}

fn sung(song_id: &str, started_at_utc: DateTime<Utc>) -> Performance {
    Performance {
        id: 0,
        song_id: song_id.into(),
        artist: "a".into(),
        title: "t".into(),
        started_at_utc,
        sung_sec: 100.0,
        length_sec: 120.0,
        finished: true,
        difficulty: Some(Difficulty::Easy),
        speed: 1.0,
        session_id: None,
        singers: vec![singer(1, None, 5000)],
    }
}

#[test]
fn add_round_trips_every_singer_and_field() {
    let dir = temp_dir();
    let db = dir.path().join("lib.db");
    // Singers on different levels: each keeps theirs, the song has no shared one.
    let anna = SingerResult { difficulty: Some(Difficulty::Medium), sang: Some(true), ..singer(1, Some("Anna"), 7450) };
    let second = SingerResult {
        voice: BOTH_VOICES,
        possible_score: 4000,
        difficulty: Some(Difficulty::Hard),
        sang: Some(false),
        mic_name: Some("Red, taped".into()),
        ..singer(2, None, 0)
    };
    let duet = Performance {
        artist: "Bob Seger".into(),
        title: "Fire Lake".into(),
        sung_sec: 187.5,
        length_sec: 210.25,
        difficulty: None,
        speed: 0.8,
        session_id: Some(3),
        singers: vec![anna, second],
        ..sung("usdb::42", at())
    };
    let alone = Performance { finished: false, singers: Vec::new(), ..sung("local::x.txt", at() + TimeDelta::minutes(5)) };

    let store_now = store(&db);
    let ids = [store_now.add(&duet).unwrap(), store_now.add(&alone).unwrap()];

    assert!(ids[0] > 0);
    let expected = vec![Performance { id: ids[0], ..duet }, Performance { id: ids[1], ..alone }];
    assert_eq!(expected, store(&db).performances().unwrap());
}

#[test]
fn a_database_of_the_version_before_opens_with_its_records_and_keeps_who_sang_from_now_on() {
    let dir = temp_dir();
    let db = dir.path().join("lib.db");
    drop(open(&db));
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch(
            "ALTER TABLE performance_singers DROP COLUMN mic_name;
             ALTER TABLE performance_singers DROP COLUMN sang;
             INSERT INTO performances VALUES (1, NULL, 's', 'a', 't', '2026-12-09T20:00:00.0000000Z', 200, 200, 1, 'Easy', 1);
             INSERT INTO performance_singers VALUES
                 (1, 1, 'Anna', 0, 4400, 10000, 10000, 'Easy'), (1, 2, NULL, 0, 0, 10000, 10000, 'Easy');",
        )
        .unwrap();

    let [before] = &store(&db).performances().unwrap()[..] else { panic!("one song") };
    assert_eq!(vec![None, None], before.singers.iter().map(|s| s.sang).collect::<Vec<_>>());
    assert_eq!(vec![Some("Anna")], before.counted_singers().map(|s| s.name.as_deref()).collect::<Vec<_>>());

    let anna = SingerResult { sang: Some(true), ..singer(1, Some("Anna"), 0) };
    store(&db).add(&Performance { singers: vec![anna], ..before.clone() }).unwrap();
    assert_eq!(Some(true), store(&db).performances().unwrap()[1].singers[0].sang);
    assert_eq!(None, store(&db).performances().unwrap()[0].singers[1].mic_name);
}

#[test]
fn performances_oldest_first() {
    let dir = temp_dir();
    let store = store(&dir.path().join("lib.db"));

    store.add(&sung("late", at() + TimeDelta::hours(1))).unwrap();
    store.add(&sung("early", at())).unwrap();

    assert_eq!(vec!["early", "late"], store.performances().unwrap().iter().map(|p| &p.song_id).collect::<Vec<_>>());
}

#[test]
fn session_stays_open_over_a_restart_until_ended() {
    let dir = temp_dir();
    let db = dir.path().join("lib.db");
    let store_now = store(&db);

    let party = store_now.start_session(Some("Anna's birthday"), at()).unwrap();
    store_now.start_session(None, at() + TimeDelta::days(1)).unwrap();
    let expected =
        SingingSession { id: party.id, name: Some("Anna's birthday".into()), started_at_utc: at(), ended_at_utc: None };
    assert_eq!(expected, store(&db).sessions().unwrap()[0]);

    store_now.end_session(party.id, at() + TimeDelta::hours(4)).unwrap();
    let sessions = store(&db).sessions().unwrap();
    assert_eq!(Some(at() + TimeDelta::hours(4)), sessions[0].ended_at_utc);
    assert_eq!((None, true), (sessions[1].name.as_deref(), sessions[1].is_open()));
}

#[test]
fn shares_the_library_database_a_rescan_keeps_the_history() {
    let dir = temp_dir();
    let database = open(&dir.path().join("lib.db"));
    let repository = SqliteSongRepository::new(database.clone());
    let failures = SqliteLoadFailureStore::new(database.clone());
    let store = SqliteSingingHistoryStore::new(database);
    let song = Song { id: "local::x.txt".into(), source_id: "local".into(), bpm: 120.0, ..Song::default() };
    let failure =
        LoadFailure { song_id: "local::y.txt".into(), reason: "broken".into(), at_utc: at(), fingerprint: "txt:1".into() };

    repository.replace_source("local", &[song]).unwrap();
    failures.save(&failure).unwrap();
    store.add(&sung("local::x.txt", at())).unwrap();
    repository.replace_source("local", &[]).unwrap();

    assert_eq!((1, 1), (store.performances().unwrap().len(), failures.all().unwrap().len()));
}

// Not from C#.
#[test]
fn a_difficulty_of_a_newer_version_is_unknown() {
    let dir = temp_dir();
    let db = dir.path().join("lib.db");
    store(&db).add(&sung("s", at())).unwrap();
    rusqlite::Connection::open(&db).unwrap().execute("UPDATE performances SET difficulty = 'Insane'", []).unwrap();

    assert_eq!(None, store(&db).performances().unwrap()[0].difficulty);
}

#[test]
fn a_session_goes_with_everything_sung_in_it_and_nothing_else_does() {
    let dir = temp_dir();
    let db = dir.path().join("lib.db");
    let kept = store(&db);
    let ids: Vec<i64> = (0..3).map(|day| kept.start_session(None, at() + TimeDelta::days(day)).unwrap().id).collect();
    for (title, session_id) in [("a", Some(ids[0])), ("b", Some(ids[0])), ("c", Some(ids[1])), ("d", None)] {
        kept.add(&Performance { session_id, ..sung(title, at()) }).unwrap();
    }
    kept.end_session(ids[0], at() + TimeDelta::hours(1)).unwrap();
    kept.end_session(ids[1], at() + TimeDelta::hours(30)).unwrap();
    let others = kept.performances().unwrap().split_off(2);

    assert!(kept.remove_session(ids[0]).unwrap());

    let after = store(&db);
    assert_eq!(others, after.performances().unwrap());
    assert_eq!(ids[1..], after.sessions().unwrap().iter().map(|s| s.id).collect::<Vec<_>>());
    let singers = "SELECT count(*) FROM performance_singers WHERE performance_id NOT IN (SELECT id FROM performances)";
    let orphans: i64 = rusqlite::Connection::open(&db).unwrap().query_row(singers, [], |row| row.get(0)).unwrap();
    assert_eq!(0, orphans);
    assert!(!kept.remove_session(ids[0]).unwrap(), "it is gone");
    assert!(!kept.remove_session(ids[2]).unwrap(), "it is open");
    assert_eq!(2, kept.sessions().unwrap().len());
}
