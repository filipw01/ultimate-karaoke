//! Not from C#: `UsdbTextStore` has no tests there. The file names are tested in `uk-core` (`usdb_text_files_tests`).

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use uk_core::songs::{UsdbCatalogEntry, UsdbTextsMode};
use uk_store::documents::{Document, UsdbTextsDocument};

use crate::{Data, entry};

fn files(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> =
        fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

fn set_written(path: &Path, unix_sec: u64) {
    let time = SystemTime::UNIX_EPOCH + Duration::from_secs(unix_sec);
    fs::File::options().write(true).open(path).unwrap().set_modified(time).unwrap();
}

#[test]
fn texts_get_readable_names() {
    let data = Data::with(&[entry(7, 1)]);
    let texts = data.texts();
    assert_eq!((0, None), (texts.count(), texts.path_of(7)));

    texts.write(7, "#TITLE:a").unwrap();
    // Not in the catalog: only its id is known.
    texts.write(8, "#TITLE:b").unwrap();

    assert_eq!(vec!["8.txt", "Artist - Title 7 [7].txt"], files(&data.texts_folder()));
    assert_eq!(2, texts.count());
    assert_eq!("#TITLE:a", fs::read_to_string(texts.path_of(7).unwrap()).unwrap());
    // The next start finds them.
    assert_eq!(texts.path_of(7), data.texts().path_of(7));
}

#[test]
fn old_names_become_readable_and_other_files_stay() {
    let data = Data::with(&[entry(7, 1)]);
    fs::create_dir_all(data.texts_folder()).unwrap();
    for file in ["7.txt", "8.txt", "notes.txt", "readme.md"] {
        fs::write(data.texts_folder().join(file), file).unwrap();
    }

    let texts = data.texts();

    assert_eq!(2, texts.count());
    assert_eq!(vec!["8.txt", "Artist - Title 7 [7].txt", "notes.txt", "readme.md"], files(&data.texts_folder()));
}

#[test]
fn song_renamed_on_usdb_has_one_file() {
    let data = Data::with(&[entry(7, 1)]);
    data.texts().write(7, "old").unwrap();
    data.catalog.upsert(&[UsdbCatalogEntry { artist: "ARTIST".into(), ..entry(7, 2) }]).unwrap();

    let texts = data.texts();
    texts.write(7, "new").unwrap();

    assert_eq!(vec!["ARTIST - Title 7 [7].txt"], files(&data.texts_folder()));
    assert_eq!("new", fs::read_to_string(texts.path_of(7).unwrap()).unwrap());
}

#[test]
fn on_disk_tells_when_each_was_fetched() {
    let data = Data::new();
    let texts = data.texts();
    texts.write(7, "a").unwrap();
    set_written(&texts.path_of(7).unwrap(), 1_700_000_000);

    assert_eq!(HashMap::from([(7, 1_700_000_000)]), texts.on_disk());
}

#[test]
fn moved_texts_keep_when_they_were_fetched_and_are_found_after_a_start() {
    let data = Data::new();
    let texts = data.texts();
    texts.write(7, "a").unwrap();
    set_written(&texts.path_of(7).unwrap(), 1_700_000_000);
    let chosen = data.path().join("chosen");
    fs::create_dir(&chosen).unwrap();
    fs::write(chosen.join("9.txt"), "from before").unwrap();

    assert_eq!(1, texts.move_to(Some(chosen.clone())).unwrap());

    assert_eq!((chosen.clone(), false), (texts.folder(), texts.is_default_folder()));
    assert_eq!(vec!["7.txt", "9.txt"], files(&chosen));
    assert_eq!(2, texts.count());
    assert_eq!(Some(&1_700_000_000), texts.on_disk().get(&7));
    assert_eq!(chosen, data.texts().folder());

    // To where they are: nothing to move.
    assert_eq!(0, texts.move_to(Some(chosen)).unwrap());
    assert_eq!(2, texts.move_to(None).unwrap());
    assert_eq!((data.texts_folder(), true), (texts.folder(), texts.is_default_folder()));
}

#[test]
fn failed_move_leaves_all_texts_where_they_were() {
    let data = Data::new();
    let texts = data.texts();
    for id in 1..=5 {
        texts.write(id, "a").unwrap();
    }
    let chosen = data.path().join("chosen");
    // A folder in the way of one of them.
    fs::create_dir_all(chosen.join("3.txt/x")).unwrap();

    assert!(texts.move_to(Some(chosen)).is_err());

    assert_eq!((data.texts_folder(), 5), (texts.folder(), texts.count()));
    assert_eq!(5, files(&data.texts_folder()).len());
}

#[test]
fn mode_and_pause_are_stored() {
    let data = Data::new();
    let texts = data.texts();
    assert_eq!((UsdbTextsMode::Loaded, false), (texts.mode(), texts.is_paused()));

    texts.set_mode(UsdbTextsMode::All).unwrap();
    texts.set_paused(true).unwrap();

    let stored = UsdbTextsDocument::load(&data.settings());
    assert_eq!(UsdbTextsDocument { mode: UsdbTextsMode::All, folder: None, paused: true }, stored);
    assert_eq!((UsdbTextsMode::All, true), (data.texts().mode(), data.texts().is_paused()));
}
