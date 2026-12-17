//! Not from C#.

use std::fs;
use std::path::Path;

use uk_core::history::SingingHistoryStore;
use uk_core::songs::SongRatingStore;
use uk_store::{DjHistory, SqliteSingingHistoryStore, SqliteSongRatingStore, import_ultrastar_dj_history};

use crate::{open, temp_dir, write};

/// DJ's tables with two sessions (the second is open), three songs and two ratings.
const HISTORY: &str = "
    CREATE TABLE singing_sessions (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT, started_utc TEXT NOT NULL, ended_utc TEXT);
    CREATE TABLE performances (id INTEGER PRIMARY KEY AUTOINCREMENT, session_id INTEGER, song_id TEXT NOT NULL,
        artist TEXT NOT NULL, title TEXT NOT NULL, started_utc TEXT NOT NULL, sung_sec REAL NOT NULL,
        length_sec REAL NOT NULL, finished INTEGER NOT NULL, difficulty TEXT, speed REAL NOT NULL);
    CREATE TABLE performance_singers (performance_id INTEGER NOT NULL, player_id INTEGER NOT NULL, name TEXT,
        voice INTEGER NOT NULL, score INTEGER NOT NULL, max_score INTEGER NOT NULL, possible_score INTEGER NOT NULL,
        difficulty TEXT, PRIMARY KEY (performance_id, player_id));
    CREATE TABLE song_ratings (song_id TEXT NOT NULL, client_id TEXT NOT NULL, liked INTEGER, accuracy INTEGER,
        at_utc TEXT NOT NULL, artist TEXT NOT NULL, title TEXT NOT NULL, PRIMARY KEY (song_id, client_id));
    INSERT INTO singing_sessions VALUES (1, 'Party', '2026-12-01T20:00:00.1234567Z', '2026-12-01T23:00:00.0000000Z'),
        (2, NULL, '2026-12-02T20:00:00.0000000Z', NULL);
    INSERT INTO performances VALUES
        (1, 1, 'a::x', 'A', 'X', '2026-12-01T20:10:00.0000000Z', 200, 200, 1, 'Easy', 1),
        (2, 2, 'a::y', 'A', 'Y', '2026-12-02T20:10:00.0000000Z', 20, 200, 0, 'Hard', 0.8),
        (3, NULL, 'usdb::7', 'B', 'Z', '2026-12-03T20:10:00.0000000Z', 200, 200, 1, NULL, 1);
    INSERT INTO performance_singers VALUES (1, 1, 'Anna', 0, 500, 1000, 1000, 'Easy'), (1, 2, NULL, 0, 0, 1000, 1000, 'Easy'),
        (2, 1, 'Ben', 0, 100, 1000, 100, 'Hard');
    INSERT INTO song_ratings VALUES ('a::x', 'phone', 5, NULL, '2026-12-01T20:20:00.5000000Z', 'A', 'X'),
        ('usdb::7', 'phone', 2, 3, '2026-12-03T20:20:00.0000000Z', 'B', 'Z');";

/// `(session id, its place)` → what the sessions are called: names tell more than ids.
fn songs(db: &Path) -> Vec<(String, Option<String>, usize)> {
    let store = SqliteSingingHistoryStore::new(open(db));
    let sessions = store.sessions().unwrap();
    let session = |id| sessions.iter().find(|s| s.id == id).unwrap().name.clone().unwrap_or("unnamed".into());
    store.performances().unwrap().into_iter().map(|p| (p.title, p.session_id.map(session), p.singers.len())).collect()
}

#[test]
fn history_and_ratings_come_along_once_and_ultrastar_djs_stay_as_they_are() {
    let dir = temp_dir();
    let (dj, db) = (dir.path().join("UltrastarDJ"), dir.path().join("lib.db"));
    fs::create_dir(&dj).unwrap();
    // It runs: what it wrote last is still beside the main file.
    let running = rusqlite::Connection::open(dj.join("library.db")).unwrap();
    running.pragma_update(None, "journal_mode", "WAL").unwrap();
    running.execute_batch(HISTORY).unwrap();
    let files = || {
        let mut files: Vec<_> = fs::read_dir(&dj).unwrap().map(|f| f.unwrap().path()).collect();
        files.sort();
        files.into_iter().map(|f| (fs::read(&f).unwrap(), f)).collect::<Vec<_>>()
    };
    let before = files();
    // Our own ids are others.
    let database = open(&db);
    let ours = SqliteSingingHistoryStore::new(database.clone());
    ours.start_session(Some("ours"), "2026-11-01T20:00:00Z".parse().unwrap()).unwrap();

    assert_eq!(DjHistory { sessions: 2, performances: 3, ratings: 2 }, import_ultrastar_dj_history(&dj, &database).unwrap());
    let expected = vec![("X".into(), Some("Party".into()), 2), ("Y".into(), Some("unnamed".into()), 1), ("Z".into(), None, 0)];
    assert_eq!(expected, songs(&db));
    let sessions = ours.sessions().unwrap();
    let open: Vec<_> = sessions.iter().map(|s| s.is_open()).collect();
    assert_eq!(vec![false, false, true], open, "one at most, the last");
    assert_eq!(sessions[0].started_at_utc, sessions[0].ended_at_utc.unwrap());

    assert_eq!(DjHistory::default(), import_ultrastar_dj_history(&dj, &database).unwrap());
    assert_eq!(expected, songs(&db));
    assert_eq!(before, files());
    let left: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert!(left.iter().all(|name| !name.to_string_lossy().contains("from-dj")), "{left:?}");
}

#[test]
fn a_later_rating_of_the_same_phone_stays() {
    let dir = temp_dir();
    let (dj, database) = (dir.path().join("library.db"), open(&dir.path().join("lib.db")));
    rusqlite::Connection::open(&dj).unwrap().execute_batch(HISTORY).unwrap();
    let store = SqliteSongRatingStore::new(database.clone());
    let import = || import_ultrastar_dj_history(dir.path(), &database).unwrap().ratings;
    assert_eq!(2, import());
    let mut ratings = store.all().unwrap();
    ratings.sort_by(|a, b| a.song_id.cmp(&b.song_id));
    ratings[0].liked = Some(1);
    ratings[0].at_utc += chrono::TimeDelta::days(1);
    ratings[1].liked = Some(1);
    ratings[1].at_utc -= chrono::TimeDelta::days(1);
    ratings.iter().for_each(|r| store.save(r).unwrap());

    assert_eq!(1, import());

    let mut liked: Vec<_> = store.all().unwrap().into_iter().map(|r| (r.song_id, r.liked)).collect();
    liked.sort();
    assert_eq!(vec![("a::x".to_owned(), Some(1)), ("usdb::7".to_owned(), Some(2))], liked);
}

#[test]
fn without_a_history_there_is_nothing_to_take_over() {
    let dir = temp_dir();
    let database = open(&dir.path().join("lib.db"));
    let dj = dir.path().join("UltrastarDJ");
    assert_eq!(DjHistory::default(), import_ultrastar_dj_history(&dj, &database).unwrap());

    // A version before the history, and a damaged file
    fs::create_dir(&dj).unwrap();
    rusqlite::Connection::open(dj.join("library.db")).unwrap().execute_batch("CREATE TABLE songs (id TEXT)").unwrap();
    assert_eq!(DjHistory::default(), import_ultrastar_dj_history(&dj, &database).unwrap());
    write(dj.join("library.db"), "not a database".repeat(100));
    assert!(import_ultrastar_dj_history(&dj, &database).is_err());
    assert!(SqliteSingingHistoryStore::new(database).performances().unwrap().is_empty());
}
