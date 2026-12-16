//! C#: `Scanner_FindsTxtFilesRecursively` of `SqliteSongRepositoryTests.cs`.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use uk_core::songs::Song;
use uk_store::{ScanError, ScanProgress, scan_folder};

use crate::{chart, temp_dir, titles, write};

fn scan(folder: &Path) -> Result<Vec<Song>, ScanError> {
    scan_folder("src", folder, |_| {}, &AtomicBool::new(false)).map(|mut songs| {
        songs.sort_by(|a, b| a.title.cmp(&b.title));
        songs
    })
}

#[test]
fn scanner_finds_txt_files_recursively() {
    let dir = temp_dir();
    let folder = dir.path().join("songs").join("Artist - Title");
    write(folder.join("Artist - Title.txt"), "#TITLE:Title\n#ARTIST:Artist\n#MP3:a.mp3\n: 0 1 0 la\nE\n");
    write(folder.join("notes.txt"), "just a note, not a song\n");

    let result = scan(&dir.path().join("songs")).unwrap();

    assert_eq!(vec!["Title"], titles(&result));
    assert_eq!(Some(folder.join("a.mp3").to_string_lossy().into_owned()), result[0].audio_path);
}

// --- Not from C# ---

#[test]
fn hidden_files_are_left_out_and_other_letter_case_is_not() {
    let dir = temp_dir();
    write(dir.path().join("a/A.TXT"), chart("A", "upper"));
    write(dir.path().join("a/.b.txt"), chart("A", "hidden file"));
    write(dir.path().join(".trash/c.txt"), chart("A", "hidden folder"));
    write(dir.path().join("a/d.txt.bak"), chart("A", "backup"));

    assert_eq!(vec!["upper"], titles(&scan(dir.path()).unwrap()));
}

#[test]
fn chosen_folder_may_be_hidden() {
    let dir = temp_dir();
    write(dir.path().join(".songs/a.txt"), chart("A", "T"));

    assert_eq!(vec!["T"], titles(&scan(&dir.path().join(".songs")).unwrap()));
}

#[cfg(unix)]
#[test]
fn linked_folders_are_followed_and_circles_end() {
    use std::os::unix::fs::symlink;
    let dir = temp_dir();
    write(dir.path().join("elsewhere/a.txt"), chart("A", "linked"));
    let songs = dir.path().join("songs");
    write(songs.join("b.txt"), chart("A", "own"));
    symlink(dir.path().join("elsewhere"), songs.join("link")).unwrap();
    symlink(&songs, songs.join("circle")).unwrap();

    assert_eq!(vec!["linked", "own"], titles(&scan(&songs).unwrap()));
}

#[test]
fn missing_folder_is_an_error_and_an_empty_one_is_not() {
    let dir = temp_dir();

    assert_eq!(Err(ScanError::FolderMissing), scan(&dir.path().join("gone")));
    assert_eq!(Ok(Vec::new()), scan(dir.path()));
}

#[test]
fn progress_is_told_every_50_files_and_at_the_end() {
    let dir = temp_dir();
    for i in 0..60 {
        write(dir.path().join(format!("{i}.txt")), if i % 2 == 0 { chart("A", "T") } else { "no song".into() });
    }

    let mut told = Vec::new();
    scan_folder("src", dir.path(), |progress| told.push(progress), &AtomicBool::new(false)).unwrap();

    assert_eq!(2, told.len());
    assert_eq!(50, told[0].found);
    assert_eq!(ScanProgress { found: 60, parsed: 30 }, told[1]);
}

#[test]
fn cancelled_scan_ends() {
    let dir = temp_dir();
    write(dir.path().join("a.txt"), chart("A", "T"));

    assert_eq!(Err(ScanError::Cancelled), scan_folder("src", dir.path(), |_| {}, &AtomicBool::new(true)));
}
