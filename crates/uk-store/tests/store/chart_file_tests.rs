//! Not from C#. How texts are decoded is tested in `uk-core` (`chart_text_tests`, `chart_fixtures_tests`).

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

    write(dir.path().join("a/.ultrastar-creator"), "0123456789ab\n");
    assert_eq!(Some("0123456789ab".into()), parse_chart("s", &path).unwrap().unwrap().creator_session);

    write(dir.path().join("a/.ultrastar-creator"), " \n");
    assert_eq!(None, parse_chart("s", &path).unwrap().unwrap().creator_session);
}

#[test]
fn notes_and_unstored_headers_come_with_the_notes() {
    let dir = temp_dir();
    let path = write(dir.path().join("a.txt"), DUET);
    let row = parse_chart("s", &path).unwrap().unwrap();
    assert_eq!((None, None, None), (row.voice1.clone(), row.voice2.clone(), row.notes.clone()));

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
