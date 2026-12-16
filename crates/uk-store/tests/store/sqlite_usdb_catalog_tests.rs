//! C#: the two tests of `UsdbTests.cs` that are about the stored catalog.

use std::collections::HashSet;

use uk_core::songs::{UsdbCatalog, UsdbCatalogEntry};
use uk_store::SqliteUsdbCatalog;

use crate::{open, temp_dir};

fn entry(id: i32, mtime: i64) -> UsdbCatalogEntry {
    UsdbCatalogEntry {
        song_id: id,
        artist: "A".into(),
        title: format!("T{id}"),
        usdb_mtime: mtime,
        views: 3,
        rating: 4.0,
        ..UsdbCatalogEntry::default()
    }
}

#[test]
fn catalog_upsert_merges_and_watermark_reflects_newest() {
    let dir = temp_dir();
    let catalog = SqliteUsdbCatalog::new(open(&dir.path().join("lib.db")));
    catalog.upsert(&[entry(1, 10), entry(2, 20), entry(3, 20)]).unwrap();
    catalog.upsert(&[UsdbCatalogEntry { title: "Renamed".into(), ..entry(2, 25) }]).unwrap();

    assert_eq!(3, catalog.count().unwrap());
    assert_eq!("Renamed", catalog.all().unwrap().iter().find(|e| e.song_id == 2).unwrap().title);
    let watermark = catalog.watermark().unwrap();
    assert_eq!(25, watermark.last_mtime);
    assert_eq!(HashSet::from([2]), watermark.ids);

    catalog.clear().unwrap();
    assert_eq!(0, catalog.count().unwrap());
    let empty = catalog.watermark().unwrap();
    assert_eq!(0, empty.last_mtime);
    assert!(empty.ids.is_empty());
}

#[test]
fn entry_to_song_uses_usdb_id_scheme() {
    let song = entry(77, 1).to_song();

    assert_eq!("usdb::77", song.id);
    assert_eq!(UsdbCatalogEntry::SOURCE_ID, song.source_id);
    assert_eq!(Some(77), song.usdb_id);
    assert_eq!(0.0, song.bpm);
}

// Not from C#.
#[test]
fn all_columns_round_trip() {
    let dir = temp_dir();
    let catalog = SqliteUsdbCatalog::new(open(&dir.path().join("lib.db")));
    let full = UsdbCatalogEntry {
        genre: Some("Pop".into()),
        year: Some(1999),
        language: Some("English".into()),
        creator: Some("dj".into()),
        edition: Some("Party".into()),
        golden_notes: true,
        rating: 3.5,
        cover_url: Some("https://usdb.example/1.jpg".into()),
        ..entry(1, 10)
    };

    catalog.upsert(&[full.clone(), entry(2, 20)]).unwrap();

    assert_eq!(vec![full, entry(2, 20)], catalog.all().unwrap());
}
