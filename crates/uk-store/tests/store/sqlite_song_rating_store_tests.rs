//! C#: `SqliteSongRatingStoreTests.cs`.

use chrono::{DateTime, TimeDelta, Utc};
use uk_core::songs::{Song, SongRating, SongRatingStore, SongRepository};
use uk_store::{SqliteSongRatingStore, SqliteSongRepository};

use crate::{open, temp_dir};

fn at() -> DateTime<Utc> {
    "2026-12-09T21:15:30Z".parse().unwrap()
}

fn rating(song_id: &str, client_id: &str, liked: Option<i32>, accuracy: Option<i32>) -> SongRating {
    SongRating {
        song_id: song_id.into(),
        client_id: client_id.into(),
        liked,
        accuracy,
        at_utc: at(),
        artist: "Nena".into(),
        title: "99 Luftballons".into(),
    }
}

#[test]
fn save_round_trips_after_reopening() {
    let dir = temp_dir();
    let db = dir.path().join("lib.db");
    let saved = [rating("usdb::42", "phoneA", Some(5), None), rating("a::/x/Roxanne.txt", "phoneA", None, Some(2))];
    let store = SqliteSongRatingStore::new(open(&db));
    saved.iter().for_each(|r| store.save(r).unwrap());

    let all = SqliteSongRatingStore::new(open(&db)).all().unwrap();

    assert_eq!(2, all.len());
    assert!(saved.iter().all(|r| all.contains(r)));
}

#[test]
fn save_same_song_and_phone_replaces_the_row() {
    let dir = temp_dir();
    let store = SqliteSongRatingStore::new(open(&dir.path().join("lib.db")));
    let later = SongRating { at_utc: at() + TimeDelta::days(1), ..rating("usdb::42", "phoneA", Some(5), Some(3)) };

    store.save(&rating("usdb::42", "phoneA", Some(2), Some(2))).unwrap();
    store.save(&rating("usdb::42", "phoneB", Some(4), Some(4))).unwrap();
    store.save(&later).unwrap();

    let all = store.all().unwrap();
    assert_eq!(2, all.len());
    assert!(all.contains(&later));
}

#[test]
fn move_gives_the_ratings_the_songs_new_id() {
    let dir = temp_dir();
    let store = SqliteSongRatingStore::new(open(&dir.path().join("lib.db")));
    for (song_id, client_id) in [("a::/old/Roxanne.txt", "phoneA"), ("a::/old/Roxanne.txt", "phoneB"), ("usdb::7", "phoneA")] {
        store.save(&rating(song_id, client_id, Some(5), Some(5))).unwrap();
    }

    store.move_song("a::/old/Roxanne.txt", "a::/new/Roxanne.txt").unwrap();

    let mut ids: Vec<String> = store.all().unwrap().into_iter().map(|r| r.song_id).collect();
    ids.sort();
    assert_eq!(vec!["a::/new/Roxanne.txt", "a::/new/Roxanne.txt", "usdb::7"], ids);
}

#[test]
fn ratings_survive_a_library_rescan() {
    let dir = temp_dir();
    let db = dir.path().join("lib.db");
    let database = open(&db);
    let (repository, store) = (SqliteSongRepository::new(database.clone()), SqliteSongRatingStore::new(database));
    let song = Song { id: "a::/x/Roxanne.txt".into(), source_id: "a".into(), bpm: 300.0, ..Song::default() };

    repository.replace_source("a", std::slice::from_ref(&song)).unwrap();
    store.save(&rating(&song.id, "phoneA", Some(4), Some(4))).unwrap();
    repository.replace_source("a", &[]).unwrap();
    repository.replace_source("a", &[song]).unwrap();

    assert_eq!(1, SqliteSongRatingStore::new(open(&db)).all().unwrap().len());
}
