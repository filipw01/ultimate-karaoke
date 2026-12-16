//! Not from C#.

use std::sync::Arc;

use uk_core::songs::{Song, SongRepository};
use uk_store::{Database, SqliteSongRepository};

use crate::{open, temp_dir, write};

#[test]
fn damaged_file_is_put_aside_and_a_new_library_begun() {
    let dir = temp_dir();
    let path = write(dir.path().join("library.db"), "this is not a database".repeat(100));

    let repository = SqliteSongRepository::new(open(&path));

    assert_eq!(Vec::<Song>::new(), repository.all().unwrap());
    assert!(dir.path().join("library.db.damaged").exists());
}

#[test]
fn missing_folder_is_an_error() {
    let dir = temp_dir();
    assert!(Database::open(&dir.path().join("no/such/folder/library.db")).is_err());
}

#[test]
fn library_of_a_newer_version_is_left_as_it_is() {
    let dir = temp_dir();
    let path = dir.path().join("library.db");
    drop(Arc::into_inner(open(&path)).unwrap());
    let raw = rusqlite::Connection::open(&path).unwrap();
    raw.pragma_update(None, "user_version", 99).unwrap();
    drop(raw);

    assert!(!open(&path).needs_rescan());

    let raw = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(99, raw.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0)).unwrap());
}
