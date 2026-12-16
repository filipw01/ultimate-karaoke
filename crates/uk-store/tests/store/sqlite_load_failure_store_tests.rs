//! C#: `SqliteLoadFailureStoreTests.cs`.

use chrono::{DateTime, Days, TimeZone, Utc};
use uk_core::songs::{LoadFailure, LoadFailureStore};
use uk_store::{SqliteLoadFailureStore, SqliteSongRepository};

use crate::{open, temp_dir};

fn failure(song_id: &str, reason: &str, at_utc: DateTime<Utc>, fingerprint: &str) -> LoadFailure {
    LoadFailure { song_id: song_id.into(), reason: reason.into(), at_utc, fingerprint: fingerprint.into() }
}

#[test]
fn save_round_trips_updates_and_removes() {
    let dir = temp_dir();
    let db = dir.path().join("lib.db");
    let at = Utc.with_ymd_and_hms(2026, 10, 6, 18, 3, 5).unwrap();
    let later = at + Days::new(1);
    let store = SqliteLoadFailureStore::new(open(&db));

    store.save(&failure("usdb::42", "no YouTube link", at, "usdb:100")).unwrap();
    store.save(&failure("usdb::42", "video removed", later, "usdb:200")).unwrap();
    store.save(&failure("a::x", "no notes", at, "txt:1")).unwrap();

    let reopened = SqliteLoadFailureStore::new(open(&db)).all().unwrap();
    let found: Vec<_> = reopened.iter().filter(|f| f.song_id == "usdb::42").collect();
    assert_eq!(vec![&failure("usdb::42", "video removed", later, "usdb:200")], found);

    store.remove("usdb::42").unwrap();
    assert_eq!(vec!["a::x"], store.all().unwrap().iter().map(|f| f.song_id.as_str()).collect::<Vec<_>>());
}

#[test]
fn shares_the_library_database() {
    let dir = temp_dir();
    let database = open(&dir.path().join("lib.db"));
    let _songs = SqliteSongRepository::new(database.clone());
    let store = SqliteLoadFailureStore::new(database);

    store.save(&failure("s1::a", "broken", Utc::now(), "txt:1")).unwrap();

    assert_eq!(1, store.all().unwrap().len());
}

// Not from C#.
#[test]
fn reads_the_time_as_ultrastar_dj_writes_it() {
    let dir = temp_dir();
    let db = dir.path().join("lib.db");
    let store = SqliteLoadFailureStore::new(open(&db));
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute("INSERT INTO load_failures VALUES ('a', 'broken', '2026-10-06T18:03:05.1234567Z', 'txt:1')", [])
        .unwrap();

    let expected = Utc.with_ymd_and_hms(2026, 10, 6, 18, 3, 5).unwrap() + chrono::TimeDelta::nanoseconds(123_456_700);
    assert_eq!(expected, store.all().unwrap()[0].at_utc);
}
