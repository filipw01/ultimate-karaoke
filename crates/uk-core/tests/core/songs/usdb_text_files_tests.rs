use std::collections::{HashMap, HashSet};

use uk_core::songs::UsdbTextsMode;
use uk_core::songs::usdb_text_files::{DownloadPlan, MAX_NAME_LENGTH, Wanted, file_name, id_of, to_fetch};

#[test]
fn file_name_is_artist_title_and_id() {
    assert_eq!("Lady Gaga - Shallow [DUET] [23775].txt", file_name(23775, "Lady Gaga", "Shallow [DUET]"));
}

#[test]
fn file_name_replaces_characters_no_file_system_allows() {
    assert_eq!("AC_DC - What_ Why_ [12].txt", file_name(12, "AC/DC", "What? Why*"));
}

#[test]
fn file_name_long_names_are_cut_the_id_stays() {
    let name = file_name(9, &"a".repeat(300), "Title");
    assert!(name.len() <= MAX_NAME_LENGTH);
    assert!(name.ends_with(" [9].txt"));
}

#[test]
fn id_of_reads_the_id() {
    for (file, id) in
        [("Lady Gaga - Shallow [DUET] [23775].txt", 23775), ("23775.txt", 23775), ("AC_DC - What_ Why_ [12].TXT", 12)]
    {
        assert_eq!(Some(id), id_of(file), "{file}");
    }
}

#[test]
fn id_of_other_files_null() {
    for file in ["notes.txt", "Song [abc].txt", "cover [12].jpg"] {
        assert_eq!(None, id_of(file), "{file}");
    }
}

/// Catalog: 1 favourite, 2 favourite but changed on USDB since download, 3 not downloaded, 4 downloaded and current.
fn plan(mode: UsdbTextsMode, favourites: &[i32]) -> DownloadPlan {
    let catalog = [(1, 100), (2, 500), (3, 100), (4, 100)].map(|(id, usdb_mtime)| Wanted { id, usdb_mtime });
    let on_disk = HashMap::from([(1, 200), (2, 300), (4, 200)]);
    to_fetch(catalog, &on_disk, mode, &favourites.iter().copied().collect::<HashSet<_>>())
}

#[test]
fn to_fetch_loaded_nothing() {
    assert!(plan(UsdbTextsMode::Loaded, &[1, 2]).ids.is_empty());
}

#[test]
fn to_fetch_favourites_missing_or_changed() {
    assert_eq!(DownloadPlan { ids: vec![2], target: 2 }, plan(UsdbTextsMode::Favourites, &[1, 2]));
}

#[test]
fn to_fetch_all_favourites_first() {
    assert_eq!(DownloadPlan { ids: vec![3, 2], target: 4 }, plan(UsdbTextsMode::All, &[3]));
}
