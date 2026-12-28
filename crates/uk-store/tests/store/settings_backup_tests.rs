use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use uk_store::settings_backup::{self, MANIFEST_NAMES, RestoreError};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::{temp_dir, write};

struct Folders {
    root: TempDir,
}

impl Folders {
    fn new() -> Self {
        let folders = Self { root: temp_dir() };
        write(folders.file("players.json"), r#"{"players":[]}"#);
        write(folders.file("marks.json"), r#"{"marks":[]}"#);
        write(folders.file("usdb.json"), r#"{"username":"host","password":"secret"}"#);
        write(folders.file("app.json.tmp"), "half written");
        write(folders.file("party.json"), r#"{"queue":[],"requests":[]}"#);
        folders
    }

    fn settings(&self) -> PathBuf {
        self.root.path().join("settings")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.settings().join(name)
    }

    fn zip(&self) -> PathBuf {
        self.root.path().join("backup.zip")
    }

    fn create(&self) -> usize {
        settings_backup::create(&self.settings(), &self.zip()).unwrap()
    }

    fn stage(&self) -> Result<(), RestoreError> {
        settings_backup::stage(&self.zip(), &self.settings())
    }

    fn apply(&self) -> usize {
        settings_backup::apply_pending(&self.settings()).unwrap()
    }
}

#[test]
fn microphones_five_to_eight_are_in_the_backup() {
    let folders = Folders::new();
    write(folders.file("players-more.json"), r#"{"players":["the fifth"]}"#);
    folders.create();
    write(folders.file("players-more.json"), r#"{"players":[]}"#);
    folders.stage().unwrap();
    folders.apply();
    assert!(fs::read_to_string(folders.file("players-more.json")).unwrap().contains("the fifth"));
}

fn zip_with(path: &Path, entries: &[&str]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    for entry in entries {
        zip.start_file(*entry, SimpleFileOptions::default()).unwrap();
        zip.write_all(b"{}").unwrap();
    }

    zip.finish().unwrap();
}

#[test]
fn create_zips_the_settings_without_the_usdb_password_or_the_last_partys_queue() {
    let folders = Folders::new();

    let files = folders.create();

    let zip = ZipArchive::new(File::open(folders.zip()).unwrap()).unwrap();
    let mut names: Vec<String> = zip.file_names().map(|name| name.unwrap().into_owned()).collect();
    names.sort();
    assert_eq!(vec!["marks.json", "players.json", MANIFEST_NAMES[0]], names);
    assert_eq!(2, files);
}

#[test]
fn stage_then_apply_restores_the_files() {
    let folders = Folders::new();
    folders.create();
    write(folders.file("players.json"), r#"{"players":["changed later"]}"#);

    folders.stage().unwrap();
    // Staged only: what runs now may still save over players.json until the app quits.
    assert!(fs::read_to_string(folders.file("players.json")).unwrap().contains("changed later"));

    assert_eq!(2, folders.apply());
    assert_eq!(r#"{"players":[]}"#, fs::read_to_string(folders.file("players.json")).unwrap());
    assert_eq!(0, folders.apply()); // applied once
}

#[test]
fn apply_keeps_the_usdb_login() {
    let folders = Folders::new();
    folders.create();
    folders.stage().unwrap();
    folders.apply();

    assert!(fs::read_to_string(folders.file("usdb.json")).unwrap().contains("secret"));
}

#[test]
fn stage_not_a_backup_fails_and_stages_nothing() {
    let folders = Folders::new();
    zip_with(&folders.zip(), &["players.json"]);

    assert!(matches!(folders.stage(), Err(RestoreError::NotABackup)));
    assert_eq!(0, folders.apply());
}

#[test]
fn stage_entry_with_a_path_fails() {
    // "../" or folders in a zip must never write outside the settings folder.
    let folders = Folders::new();
    for evil in ["../evil.json", "folder/evil.json", "..\\evil.json", "C:evil.json", "evil.exe", "folder/"] {
        zip_with(&folders.zip(), &[MANIFEST_NAMES[0], evil]);

        assert!(matches!(folders.stage(), Err(RestoreError::UnexpectedFiles)), "{evil}");
        assert_eq!(0, folders.apply(), "{evil}");
    }
}

#[test]
fn stage_not_a_zip_fails() {
    let folders = Folders::new();
    write(folders.zip(), "hello");

    assert!(matches!(folders.stage(), Err(RestoreError::Unreadable(_))));
}

#[test]
fn a_backup_from_before_the_manifests_new_name_is_restored() {
    let folders = Folders::new();
    zip_with(&folders.zip(), &["app.json", "ultrastar-dj-backup.json"]);

    folders.stage().unwrap();

    assert_eq!(1, folders.apply());
}

#[test]
fn stage_replaces_what_was_staged_before() {
    let folders = Folders::new();
    folders.create();
    folders.stage().unwrap();
    zip_with(&folders.zip(), &[MANIFEST_NAMES[0], "app.json"]);

    folders.stage().unwrap();

    assert_eq!(1, folders.apply());
}
