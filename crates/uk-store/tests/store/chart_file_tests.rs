//! Not from C#. How texts are decoded is tested in `uk-core` (`chart_text_tests`, `chart_fixtures_tests`).

use std::path::Path;

use uk_core::songs::{FileExistence, Song};
use uk_store::{DiskFiles, last_write_utc, parse_chart, with_notes};

use crate::{chart, temp_dir, write};

const DUET: &str =
    "#TITLE:Shallow\n#ARTIST:Both\n#BPM:300\n#P1:Bradley\n#P2:Lady\n#COMMENT:hi\nP1\n: 0 1 0 la\nP2\n: 4 1 0 la\nE\n";

#[test]
fn windows1252_chart_is_read_with_its_letters() {
    let dir = temp_dir();
    let path = write(dir.path().join("a.txt"), b"#TITLE:Caf\xe9\n#ARTIST:Bj\xf6rk\n#BPM:300\n: 0 1 0 la\nE\n");

    let song = parse_chart("s", &path).unwrap().unwrap();

    assert_eq!(("Café", "Björk"), (song.title.as_str(), song.artist.as_str()));
}

#[test]
fn creator_session_comes_from_the_folder() {
    let dir = temp_dir();
    let path = write(dir.path().join("a/a.txt"), chart("A", "T"));
    assert_eq!(None, parse_chart("s", &path).unwrap().unwrap().creator_session);

    write(dir.path().join("a/.ultimate-karaoke"), "0123456789ab\n");
    assert_eq!(Some("0123456789ab".into()), parse_chart("s", &path).unwrap().unwrap().creator_session);

    write(dir.path().join("a/.ultimate-karaoke"), " \n");
    assert_eq!(None, parse_chart("s", &path).unwrap().unwrap().creator_session);
}

/// Song folders made before the file had its name of today.
#[test]
fn creator_session_under_its_old_name_counts() {
    let dir = temp_dir();
    let path = write(dir.path().join("a/a.txt"), chart("A", "T"));
    let old = write(dir.path().join("a/.ultrastar-creator"), "0123456789ab");
    assert_eq!(Some("0123456789ab".into()), parse_chart("s", &path).unwrap().unwrap().creator_session);
    assert!(old.is_file(), "it stays as it is");

    write(dir.path().join("a/.ultimate-karaoke"), "ba9876543210");
    assert_eq!(Some("ba9876543210".into()), parse_chart("s", &path).unwrap().unwrap().creator_session);
}

#[test]
fn notes_and_unstored_headers_come_with_the_notes() {
    let dir = temp_dir();
    let path = write(dir.path().join("a.txt"), DUET);
    let row = parse_chart("s", &path).unwrap().unwrap();
    assert_eq!((Some("Bradley"), Some("Lady")), (row.voice_name(0), row.voice_name(1)));
    assert!(row.notes.is_none() && row.comment.is_none());

    let song = with_notes(&row).unwrap();

    assert_eq!(
        (Some("Bradley"), Some("Lady"), Some("hi")),
        (song.voice1.as_deref(), song.voice2.as_deref(), song.comment.as_deref())
    );
    assert_eq!(2, song.notes.as_ref().unwrap().len());
    // Songs that have notes (USDB) or no chart stay as they are; a chart that is gone is an error.
    std::fs::remove_file(&path).unwrap();
    assert_eq!(song, with_notes(&song).unwrap());
    assert_eq!(Song::default(), with_notes(&Song::default()).unwrap());
    assert!(with_notes(&row).is_err());
}

#[test]
fn disk_files_knows_files_only() {
    let dir = temp_dir();
    let path = write(dir.path().join("a.txt"), "hello").to_string_lossy().into_owned();
    let folder = dir.path().to_string_lossy().into_owned();

    assert!(DiskFiles.exists(&path));
    assert!(!DiskFiles.exists(&folder));
    assert_eq!(Some("hello".into()), DiskFiles.read_text(&path));
    assert_eq!(None, DiskFiles.read_text(&folder));
    assert!(last_write_utc(&path).is_some());
    assert_eq!(None, last_write_utc(&folder));
}

/// Every file a chart can name.
const FILES: [&str; 6] = ["MP3", "VOCALS", "INSTRUMENTAL", "VIDEO", "COVER", "BACKGROUND"];

/// The path the song has for the file that the chart calls `name`, for each of `FILES`, below `folder`.
fn found(folder: &Path, name: &str) -> Vec<String> {
    let headers: String = FILES.iter().map(|tag| format!("#{tag}:{name}\n")).collect();
    let path = write(folder.join("a.txt"), format!("#TITLE:T\n#ARTIST:A\n#BPM:300\n{headers}: 0 1 0 la\nE\n"));
    let song = parse_chart("s", &path).unwrap().unwrap();
    let files =
        [song.audio_path, song.vocals_path, song.instrumental_path, song.video_path, song.cover_path, song.background_path];
    let inside = |file: Option<String>| Path::new(&file.unwrap()).strip_prefix(folder).unwrap().to_str().unwrap().to_owned();
    files.into_iter().map(inside).collect()
}

/// The sixfold `name`; a video file, so that `#VIDEO` takes it.
fn all(name: &str) -> Vec<String> {
    vec![name.to_owned(); FILES.len()]
}

// The other systems find these files themselves and have no two names that differ only in case.

#[cfg(target_os = "linux")]
#[test]
fn a_file_in_another_case_is_found() {
    for (named, there) in [("song.mp4", "song.MP4"), ("Song.MP4", "song.mp4"), ("CAFÉ Żółć.mp4", "Café ŻÓŁĆ.mp4")] {
        let dir = temp_dir();
        write(dir.path().join(there), "x");
        let chart = dir.path().join("a.txt");
        assert_eq!(all(there), found(dir.path(), named));
        assert!(std::fs::read_to_string(chart).unwrap().contains(&format!("#MP3:{named}\n")), "the chart stays as it is");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn the_exact_name_comes_first() {
    let dir = temp_dir();
    for name in ["song.MP4", "song.mp4", "SONG.mp4"] {
        write(dir.path().join(name), "x");
    }
    assert_eq!(all("song.mp4"), found(dir.path(), "song.mp4"));
}

#[cfg(target_os = "linux")]
#[test]
fn of_two_files_in_another_case_none_is_taken() {
    let dir = temp_dir();
    for name in ["song.MP4", "SONG.mp4"] {
        write(dir.path().join(name), "x");
    }
    assert_eq!(all("song.mp4"), found(dir.path(), "song.mp4"));
}

#[test]
fn a_missing_file_keeps_the_name_in_the_chart() {
    let dir = temp_dir();
    write(dir.path().join("song.mp3"), "x");
    std::fs::create_dir(dir.path().join("SONG.MP4")).unwrap();
    assert_eq!(all("song.mp4"), found(dir.path(), "song.mp4"));
}

#[cfg(target_os = "linux")]
#[test]
fn files_outside_the_folder_are_not_searched_for() {
    let dir = temp_dir();
    let folder = dir.path().join("song");
    write(dir.path().join("SONG.mp4"), "x");
    write(folder.join("more/SONG.mp4"), "x");
    for name in ["../song.mp4", "more/song.mp4"] {
        assert_eq!(all(name), found(&folder, name));
    }
    let elsewhere = dir.path().join("song.mp4").to_string_lossy().into_owned();
    let path = write(folder.join("a.txt"), format!("#TITLE:T\n#ARTIST:A\n#BPM:300\n#MP3:{elsewhere}\n: 0 1 0 la\nE\n"));
    assert_eq!(Some(elsewhere), parse_chart("s", &path).unwrap().unwrap().audio_path);
}
