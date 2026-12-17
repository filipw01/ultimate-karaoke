//! Not from C#: a copy of Ultrastar DJ's data folder in `$DJ_DATA`: what of it arrives here. Skipped without it. Nothing in
//! the folder is changed: everything happens in temporary copies. Songs are read where the sources say they are.
//!
//! `DJ_DATA=… cargo test -p uk-store real_dj_data -- --nocapture`

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, mpsc};

use serde_json::Value;
use uk_core::history::SingingHistoryStore;
use uk_core::songs::{Song, SongRatingStore, SongRepository};
use uk_store::{
    JsonSettingsStore, Library, LibraryTiming, SqliteLoadFailureStore, SqliteSingingHistoryStore, SqliteSongRatingStore,
    SqliteSongRepository, SqliteUsdbCatalog, import_ultrastar_dj, import_ultrastar_dj_history,
};

use crate::{open, temp_dir};

fn dj_data() -> Option<PathBuf> {
    std::env::var_os("DJ_DATA").map(PathBuf::from)
}

/// Every value that is no object or array, by its path: `players[0].mic.deviceId`. Empty ones count as values.
fn values(of: &Value, path: &str, into: &mut BTreeMap<String, Value>) {
    match of {
        Value::Object(fields) if !fields.is_empty() => {
            fields.iter().for_each(|(name, value)| values(value, &format!("{path}.{name}"), into));
        }
        Value::Array(items) if !items.is_empty() => {
            items.iter().enumerate().for_each(|(i, value)| values(value, &format!("{path}[{i}]"), into));
        }
        value => drop(into.insert(path.to_owned(), value.clone())),
    }
}

fn values_of(file: &Path) -> BTreeMap<String, Value> {
    let json = fs::read(file).unwrap();
    let mut found = BTreeMap::new();
    values(&serde_json::from_slice(json.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&json)).unwrap(), "", &mut found);
    found
}

fn is_same(a: &Value, b: &Value) -> bool {
    a == b || a.as_f64().is_some_and(|a| b.as_f64() == Some(a))
}

#[test]
fn every_settings_document_arrives_with_its_values() {
    let Some(data) = dj_data() else { return };
    let dir = temp_dir();
    let import = import_ultrastar_dj(&data, dir.path()).unwrap();
    println!("Imported: {:?}, unknown here: {:?}", import.imported, import.unknown);

    let mut changed = Vec::new();
    for entry in fs::read_dir(data.join("settings")).unwrap() {
        let name = entry.unwrap().file_name();
        let here = dir.path().join(&name);
        let name = name.to_string_lossy();
        if !here.exists() {
            println!("{name}: not taken over");
            continue;
        }

        let (there, here) = (values_of(&data.join("settings").join(&*name)), values_of(&here));
        let only_in = |a: &BTreeMap<String, Value>, b: &BTreeMap<String, Value>| -> Vec<String> {
            a.keys().filter(|key| !b.contains_key(*key)).cloned().collect()
        };
        println!("{name}: {} values; dropped {:?}; new {:?}", there.len(), only_in(&there, &here), only_in(&here, &there));
        // Without the values: one of the documents holds a password.
        let other = there.iter().filter(|(key, value)| here.get(*key).is_some_and(|here| !is_same(value, here)));
        changed.extend(other.map(|(key, _)| format!("{name}{key}")));
    }

    assert_eq!(Vec::<&str>::new(), import.unreadable);
    assert_eq!(Vec::<String>::new(), changed);
}

#[test]
fn the_library_is_upgraded_and_a_scan_finds_what_dj_found() {
    let Some(data) = dj_data() else { return };
    let dir = temp_dir();
    let file = dir.path().join("library.db");
    fs::copy(data.join("library.db"), &file).unwrap();
    let before = rows(&file);

    let database = open(&file);
    let repository = SqliteSongRepository::new(database.clone());
    let after = rows(&file);
    println!("Schema {} -> {}, rescan: {}", before.0, after.0, repository.needs_rescan());
    println!("Rows: {:?}", after.1);
    assert_eq!(before.1, after.1);
    println!(
        "Songs that failed to load: {}",
        uk_core::songs::LoadFailureStore::all(&SqliteLoadFailureStore::new(database.clone())).unwrap().len()
    );

    import_ultrastar_dj(&data, dir.path()).unwrap();
    let from_dj = by_id(&repository.all().unwrap());
    let usdb = Arc::new(SqliteUsdbCatalog::new(database));
    let (sender, _events) = mpsc::channel();
    let on_event = Box::new(move |event| drop(sender.send(event)));
    let settings = JsonSettingsStore::new(dir.path());
    let library = Library::open(settings, repository, usdb, LibraryTiming::default(), on_event).unwrap();
    for source in library.sources() {
        if library.is_reachable_now(&source.id) {
            library.rescan(&source.id, |_| {}, &AtomicBool::new(false)).unwrap();
        } else {
            println!("The folder of {} is not there", source.label);
        }
    }

    let scanned = by_id(&library.songs());
    let ids = |songs: &BTreeMap<String, Song>| songs.keys().cloned().collect::<BTreeSet<_>>();
    println!("Only DJ has: {:#?}", ids(&from_dj).difference(&ids(&scanned)).collect::<Vec<_>>());
    println!("Only we have: {:#?}", ids(&scanned).difference(&ids(&from_dj)).collect::<Vec<_>>());
    let mut differences = 0;
    for (id, ours) in &scanned {
        // The one column DJ does not have.
        let ours = Song { creator_session: None, ..ours.clone() };
        if let Some(theirs) = from_dj.get(id).filter(|theirs| **theirs != ours) {
            differences += 1;
            let (mut a, mut b) = (BTreeMap::new(), BTreeMap::new());
            values(&serde_json::to_value(theirs).unwrap(), "", &mut a);
            values(&serde_json::to_value(&ours).unwrap(), "", &mut b);
            let fields = a.keys().chain(b.keys()).collect::<BTreeSet<_>>();
            for field in fields.into_iter().filter(|field| a.get(*field) != b.get(*field)) {
                println!("{id} {field}: DJ {:?}, here {:?}", a.get(field), b.get(field));
            }
        }
    }
    println!("{} songs compared, {differences} read differently", scanned.len());
}

/// Into a new library, as on a first start.
#[test]
fn the_history_and_the_ratings_arrive() {
    let Some(data) = dj_data() else { return };
    let dir = temp_dir();
    let database = open(&dir.path().join("library.db"));

    let imported = import_ultrastar_dj_history(&data, &database).unwrap();

    let history = SqliteSingingHistoryStore::new(database.clone());
    let (sessions, performances) = (history.sessions().unwrap(), history.performances().unwrap());
    let ratings = SqliteSongRatingStore::new(database).all().unwrap();
    println!("{imported:?}");
    for p in &performances {
        let singers: Vec<_> = p.singers.iter().map(|s| (s.player_id, s.share(), s.took_part())).collect();
        println!("{} session {:?}, {:.0} of {:.0} s: {singers:?}", p.started_at_utc, p.session_id, p.sung_sec, p.length_sec);
    }
    let copy = dir.path().join("dj.db");
    fs::copy(data.join("library.db"), &copy).unwrap();
    let there = rows(&copy).1;
    let singers = performances.iter().map(|p| p.singers.len()).sum();
    let found = [sessions.len(), performances.len(), singers, ratings.len()];
    let tables = ["singing_sessions", "performances", "performance_singers", "song_ratings"];
    assert_eq!(tables.map(|table| there.get(table).copied().unwrap_or(0)), found.map(|count| count as i64));
}

fn by_id(songs: &[Song]) -> BTreeMap<String, Song> {
    songs.iter().map(|song| (song.id.clone(), song.clone())).collect()
}

/// The schema's version, and how many rows each table has that DJ made.
fn rows(file: &Path) -> (i64, BTreeMap<String, i64>) {
    let database = rusqlite::Connection::open(file).unwrap();
    let version = database.pragma_query_value(None, "user_version", |row| row.get(0)).unwrap();
    let mut tables =
        database.prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'").unwrap();
    let tables: Vec<String> = tables.query_map([], |row| row.get(0)).unwrap().map(Result::unwrap).collect();
    let count = |table: &String| database.query_row(&format!("SELECT count(*) FROM \"{table}\""), [], |row| row.get(0)).unwrap();
    (version, tables.iter().map(|table| (table.clone(), count(table))).collect())
}
