use uk_core::songs::{Song, SongMarks};

fn song(id: String, source_id: &str, title: &str, artist: &str) -> Song {
    Song { id, source_id: source_id.into(), title: title.into(), artist: artist.into(), bpm: 300.0, ..Song::default() }
}

fn local(path: &str) -> Song {
    local_named(path, "Roxanne", "The Police")
}

fn local_named(path: &str, title: &str, artist: &str) -> Song {
    Song { txt_path: Some(path.into()), ..song(format!("a::{path}"), "a", title, artist) }
}

fn usdb(id: i32) -> Song {
    Song { usdb_id: Some(id), ..song(format!("usdb::{id}"), "usdb", "Roxanne", "The Police") }
}

fn marked_ids(marks: &SongMarks) -> Vec<&str> {
    marks.all().map(|m| m.song_id.as_str()).collect()
}

#[test]
fn set_favourite_is_found_again() {
    let mut marks = SongMarks::default();
    let song = local("/Music/Police/Roxanne.txt");
    marks.set(&song, |m| m.favourite = true);

    assert!(marks.of(&song).unwrap().favourite);
    assert!(marks.favourite_ids().contains(&song.id));
}

#[test]
fn set_blacklisted_is_kept_and_listed() {
    let mut marks = SongMarks::default();
    let song = usdb(7);
    marks.set(&song, |m| m.blacklisted = true);

    assert!(marks.of(&song).unwrap().blacklisted);
    assert!(marks.blacklisted_ids().contains(&song.id));

    marks.set(&song, |m| m.blacklisted = false);
    assert_eq!(None, marks.of(&song)); // nothing left worth keeping
    assert!(marks.blacklisted_ids().is_empty());
}

#[test]
fn set_broken_with_note_keeps_the_note() {
    let mut marks = SongMarks::default();
    let song = usdb(42);
    marks.set(&song, |m| {
        m.broken = true;
        m.note = Some("lyrics 1 s late".into());
    });

    let mark = marks.of(&song).unwrap();
    assert_eq!((Some("lyrics 1 s late"), true), (mark.note.as_deref(), mark.broken));
    assert!(marks.broken_ids().contains(&song.id));
}

#[test]
fn set_nothing_left_removes_the_mark() {
    let mut marks = SongMarks::default();
    let song = usdb(42);
    marks.set(&song, |m| m.favourite = true);
    marks.set(&song, |m| m.favourite = false);

    assert_eq!(None, marks.of(&song));
    assert_eq!(0, marks.all().len());
}

#[test]
fn set_note_only_is_kept() {
    // A note is worth keeping even after "broken" was switched off (e.g. "fixed the GAP").
    assert!(SongMarks::default().set(&usdb(1), |m| m.note = Some("fixed GAP".into())).is_some());
}

#[test]
fn reattach_local_song_moved_folder_finds_it_by_artist_and_title() {
    // The id of a local song contains its path: after moving the folder the mark must follow the song.
    let mut marks = SongMarks::default();
    marks.set(&local("/Volumes/Old/Police/Roxanne.txt"), |m| m.favourite = true);

    let after = local("/Volumes/New/Police/Roxanne.txt");
    assert!(marks.reattach(std::slice::from_ref(&after)));

    assert!(marks.of(&after).unwrap().favourite);
    assert_eq!(vec![after.id.as_str()], marked_ids(&marks));
}

#[test]
fn reattach_ignores_case_and_spaces() {
    let mut marks = SongMarks::default();
    marks.set(&local("/old/x.txt"), |m| m.broken = true);
    marks.reattach(&[local_named("/new/x.txt", " roxanne", "the police ")]);

    assert_eq!(1, marks.broken_ids().len());
    assert!(marks.broken_ids().contains("a::/new/x.txt"));
}

#[test]
fn reattach_song_still_there_leaves_the_mark_alone() {
    // Two copies of a song in two folders: the marked one is still present — the other copy stays unmarked.
    let marked = local("/a/Roxanne.txt");
    let copy = local("/b/Roxanne.txt");
    let mut marks = SongMarks::default();
    marks.set(&marked, |m| m.favourite = true);

    assert!(!marks.reattach(&[marked, copy.clone()]));
    assert_eq!(None, marks.of(&copy));
}

#[test]
fn reattach_never_moves_usdb_marks() {
    // USDB ids are stable; a USDB song that left the catalog keeps its mark for when it comes back.
    let mut marks = SongMarks::default();
    marks.set(&usdb(42), |m| m.favourite = true);

    assert!(!marks.reattach(&[local("/x/Roxanne.txt")]));
    assert_eq!(vec!["usdb::42"], marked_ids(&marks));
}

#[test]
fn reattach_target_already_marked_keeps_both() {
    let present = local("/new/Roxanne.txt");
    let mut marks = SongMarks::default();
    marks.set(&local("/old/Roxanne.txt"), |m| m.favourite = true);
    marks.set(&present, |m| m.broken = true);

    assert!(!marks.reattach(std::slice::from_ref(&present)));
    assert_eq!(2, marks.all().len());
    assert!(!marks.of(&present).unwrap().favourite);
}

#[test]
fn reattach_only_within_the_same_source() {
    // A source switched off takes its songs out of the library: its marks must not jump to a copy elsewhere.
    let mut marks = SongMarks::default();
    marks.set(&local("/a/Roxanne.txt"), |m| m.favourite = true);
    let other_source = song("b::/b/Roxanne.txt".into(), "b", "Roxanne", "The Police");

    assert!(!marks.reattach(std::slice::from_ref(&other_source)));
    assert_eq!(None, marks.of(&other_source));
}
