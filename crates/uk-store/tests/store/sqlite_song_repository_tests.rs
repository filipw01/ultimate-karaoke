//! C#: `SqliteSongRepositoryTests.cs`. Its last test, of the scanner, is in `folder_scanner_tests`.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use uk_core::songs::{Song, SongRepository};
use uk_store::{ChartChanges, SqliteSongRepository};

use crate::{open, temp_dir};

fn song(id: &str, source: &str) -> Song {
    Song {
        id: id.into(),
        source_id: source.into(),
        title: format!("Title {id}"),
        artist: "Artist".into(),
        bpm: 300.5,
        gap_ms: 16528.0,
        year: Some(1999),
        language: Some("English".into()),
        txt_path: Some(format!("/x/{id}.txt")),
        audio_path: Some("/x/a.mp3".into()),
        youtube_id: Some("dQw4w9WgXcQ".into()),
        video_gap_sec: Some(19.5),
        end_ms: Some(120_000.0),
        is_duet: true,
        tags: Some("Draft, Christmas".into()),
        ..Song::default()
    }
}

fn repository(path: &Path) -> SqliteSongRepository {
    SqliteSongRepository::new(open(path))
}

/// A library as `version` of Ultrastar DJ left it, with one song.
fn old_library(folder: &Path, version: i32) -> PathBuf {
    let columns: String = [
        (2, ", is_duet INTEGER NOT NULL DEFAULT 0"),
        (3, ", instrumental_path TEXT"),
        (4, ", vocals_path TEXT"),
        (5, ", tags TEXT"),
        (6, ", creator_session TEXT"),
    ]
    .iter()
    .filter(|(added_by, _)| *added_by <= version)
    .map(|(_, column)| *column)
    .collect();
    let path = folder.join("lib.db");
    Connection::open(&path)
        .unwrap()
        .execute_batch(&format!(
            "CREATE TABLE songs (id TEXT PRIMARY KEY, source_id TEXT NOT NULL, title TEXT NOT NULL, artist TEXT NOT NULL,
                bpm REAL NOT NULL, gap_ms REAL NOT NULL, year INTEGER, language TEXT, genre TEXT, edition TEXT, creator TEXT,
                txt_path TEXT, audio_path TEXT, video_path TEXT, cover_path TEXT, background_path TEXT, youtube_id TEXT,
                video_gap_sec REAL, start_sec REAL, end_ms REAL, usdb_id INTEGER, usdb_views INTEGER{columns});
             INSERT INTO songs (id, source_id, title, artist, bpm, gap_ms) VALUES ('s1::a', 's1', 'Old', 'Artist', 300, 0);
             PRAGMA user_version={version};"
        ))
        .unwrap();
    path
}

fn ids(repository: &SqliteSongRepository) -> Vec<String> {
    let mut ids: Vec<String> = repository.all().unwrap().into_iter().map(|song| song.id).collect();
    ids.sort();
    ids
}

#[test]
fn old_library_gets_the_duet_column_and_asks_for_a_rescan() {
    // A library written before duets were known (schema 1): its local songs were never checked for a second voice.
    let dir = temp_dir();
    let repository = repository(&old_library(dir.path(), 1));

    assert!(repository.needs_rescan());
    let songs = repository.all().unwrap();
    assert_eq!(1, songs.len());
    assert!(!songs[0].is_duet);
}

#[test]
fn version4_library_gets_the_tags_column_and_asks_for_a_rescan() {
    // #TAGS was skipped before schema 5: the tags (and drafts) are only known after scanning the files again.
    let dir = temp_dir();
    let db = old_library(dir.path(), 4);
    {
        let repository = repository(&db);
        assert!(repository.needs_rescan());
        assert_eq!(None, repository.all().unwrap()[0].tags);
        repository.replace_source("s1", &[song("s1::a", "s1")]).unwrap();
    }

    let reopened = repository(&db);
    assert!(!reopened.needs_rescan());
    assert!(reopened.all().unwrap()[0].is_draft());
}

#[test]
fn new_library_needs_no_rescan() {
    let dir = temp_dir();
    assert!(!repository(&dir.path().join("lib.db")).needs_rescan());
}

#[test]
fn replace_source_round_trips_all_columns() {
    let dir = temp_dir();
    let repository = repository(&dir.path().join("lib.db"));
    let original = song("s1::a", "s1");

    repository.replace_source("s1", std::slice::from_ref(&original)).unwrap();

    assert_eq!(vec![original], repository.all().unwrap());
}

#[test]
fn replace_source_only_touches_that_source() {
    let dir = temp_dir();
    let repository = repository(&dir.path().join("lib.db"));
    repository.replace_source("s1", &[song("s1::a", "s1"), song("s1::b", "s1")]).unwrap();
    repository.replace_source("s2", &[song("s2::c", "s2")]).unwrap();

    repository.replace_source("s1", &[song("s1::z", "s1")]).unwrap();

    assert_eq!(vec!["s1::z", "s2::c"], ids(&repository));
    assert_eq!(1, repository.count_by_source("s1").unwrap());
    assert_eq!(1, repository.count_by_source("s2").unwrap());
}

#[test]
fn remove_source_deletes_its_songs() {
    let dir = temp_dir();
    let repository = repository(&dir.path().join("lib.db"));
    repository.replace_source("s1", &[song("s1::a", "s1")]).unwrap();

    repository.remove_source("s1").unwrap();

    assert_eq!(Vec::<Song>::new(), repository.all().unwrap());
}

#[test]
fn reopen_keeps_data() {
    let dir = temp_dir();
    let db = dir.path().join("lib.db");
    repository(&db).replace_source("s1", &[song("s1::a", "s1")]).unwrap();

    assert_eq!(1, repository(&db).all().unwrap().len());
}

// --- Not from C# ---

#[test]
fn version5_library_gets_the_creator_session_column_and_asks_for_a_rescan() {
    let dir = temp_dir();
    let repository = repository(&old_library(dir.path(), 5));

    assert!(repository.needs_rescan());
    assert_eq!(None, repository.all().unwrap()[0].creator_session);
}

#[test]
fn columns_that_songs_rarely_have_round_trip() {
    let dir = temp_dir();
    let repository = repository(&dir.path().join("lib.db"));
    let original = Song {
        genre: Some("Pop".into()),
        edition: Some("Party".into()),
        creator: Some("dj".into()),
        instrumental_path: Some("/x/i.ogg".into()),
        vocals_path: Some("/x/v.ogg".into()),
        video_path: Some("/x/v.mp4".into()),
        cover_path: Some("/x/c.jpg".into()),
        background_path: Some("/x/b.jpg".into()),
        start_sec: Some(1.5),
        usdb_id: Some(7),
        usdb_views: Some(8),
        creator_session: Some("0123456789ab".into()),
        ..song("s1::a", "s1")
    };

    repository.replace_source("s1", std::slice::from_ref(&original)).unwrap();

    assert_eq!(vec![original], repository.all().unwrap());
}

#[test]
fn all_is_ordered_by_artist_and_title_in_any_case() {
    let dir = temp_dir();
    let repository = repository(&dir.path().join("lib.db"));
    let named = |id: &str, artist: &str, title: &str| Song { artist: artist.into(), title: title.into(), ..song(id, "s1") };
    repository
        .replace_source("s1", &[named("1", "b", "x"), named("2", "A", "z"), named("3", "a", "Y"), named("4", "C", "x")])
        .unwrap();

    let order: Vec<String> = repository.all().unwrap().into_iter().map(|song| song.id).collect();
    assert_eq!(vec!["3", "2", "1", "4"], order);
}

#[test]
fn apply_writes_and_removes_single_songs() {
    let dir = temp_dir();
    let repository = repository(&dir.path().join("lib.db"));
    let kept = song("s1::kept", "s1");
    repository.replace_source("s1", &[kept.clone(), song("s1::changed", "s1"), song("s1::gone", "s1")]).unwrap();
    let changed = Song { title: "Other".into(), ..song("s1::changed", "s1") };

    let updated = vec![changed.clone(), song("s1::new", "s1")];
    repository.apply(&ChartChanges { updated, removed: vec!["s1::gone".into()] }).unwrap();

    assert_eq!(vec!["s1::changed", "s1::kept", "s1::new"], ids(&repository));
    assert_eq!(Some(changed), repository.by_chart("s1", "changed").unwrap());
    assert_eq!(Some(kept), repository.by_chart("s1", "kept").unwrap());
    assert_eq!(None, repository.by_chart("s1", "gone").unwrap());
}

#[test]
fn at_or_below_finds_a_chart_or_a_folder_but_no_neighbours() {
    let dir = temp_dir();
    let repository = repository(&dir.path().join("lib.db"));
    let root = dir.path().join("songs");
    let charts = ["ab/1.txt", "ab/cd/2.txt", "ab c/3.txt", "ab.txt", "a/4.txt", "ab%/5.txt"].map(|chart| {
        let path = root.join(chart).to_string_lossy().into_owned();
        Song { txt_path: Some(path.clone()), ..song(&format!("s1::{path}"), "s1") }
    });
    repository.replace_source("s1", &charts).unwrap();
    let found = |path: PathBuf| {
        let mut ids: Vec<String> = repository.at_or_below("s1", &path).unwrap().into_iter().map(|song| song.id).collect();
        ids.sort();
        ids
    };

    assert_eq!(vec![charts[0].id.clone(), charts[1].id.clone()], found(root.join("ab")));
    assert_eq!(vec![charts[3].id.clone()], found(root.join("ab.txt")));
    assert_eq!(6, found(root.clone()).len());
    assert_eq!(Vec::<String>::new(), found(root.join("b")));
    assert_eq!(Vec::<Song>::new(), repository.at_or_below("s2", &root).unwrap());
}

#[test]
fn existing_library_rescans_and_keeps_both_duet_header_forms_before_playback() {
    let dir = temp_dir();
    let db = old_library(dir.path(), 7);
    let repo = repository(&db);
    assert!(repo.needs_rescan());
    let mut charts = Vec::new();
    for (tag, title, first, second) in [
        ("P", "Die With A Smile", "Bruno Mars", "Lady Gaga"),
        ("DUETSINGERP", "Under Pressure", "Freddie Mercury", "David Bowie, the lower voice"),
    ] {
        let text =
            format!("#TITLE:{title}\n#ARTIST:Both\n#{tag}1:{first}\n#{tag}2:{second}\nP 1\n: 0 1 0 la\nP 2\n: 4 1 0 la\nE\n");
        let file = crate::write(dir.path().join(format!("{tag}.txt")), text);
        let chart = uk_store::parse_chart("s1", &file).unwrap().unwrap();
        assert!(chart.is_duet && chart.notes.is_none());
        assert_eq!((Some(first), Some(second)), (chart.voice_name(0), chart.voice_name(1)));
        charts.push(chart);
    }
    repo.replace_source("s1", &charts).unwrap();
    drop(repo);
    let reopened = repository(&db);
    assert!(!reopened.needs_rescan());
    assert_eq!(charts, reopened.all().unwrap());
}
