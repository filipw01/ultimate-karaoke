//! Not from C#: Ultrastar DJ's service has no tests of its own.

use std::sync::Arc;

use uk_app::ratings::Ratings;
use uk_core::playback::PlaybackState::{Countdown, Loaded, Playing, Score};
use uk_core::songs::Song;
use uk_core::songs::ultrastar_parser::parse_song;
use uk_store::{Database, SqliteSongRatingStore};

fn open(folder: &tempfile::TempDir) -> Ratings {
    let database = Arc::new(Database::open(&folder.path().join("library.db")).unwrap());
    Ratings::open(SqliteSongRatingStore::new(database)).unwrap()
}

fn song(folder: &str) -> Song {
    let text = "#TITLE:Waterloo\n#ARTIST:ABBA\n#MP3:a.mp3\n#BPM:120\nE\n";
    let song = parse_song(&format!("/{folder}/a.txt"), "files", text).unwrap();
    Song { id: format!("files::{folder}/a.txt"), ..song }
}

#[test]
fn phones_rate_from_a_song_sung_through_until_the_next_one_starts() {
    let folder = tempfile::tempdir().unwrap();
    let (ratings, song) = (open(&folder), song("a"));
    ratings.song_sung(&song, false);
    assert_eq!(None, ratings.round(), "broken off");
    assert!(!ratings.rate(&song.id, "phone", Some(5), None));

    ratings.song_sung(&song, true);
    let round = ratings.round().unwrap();
    ratings.stage_changed(Score);
    ratings.stage_changed(Loaded);
    assert_eq!(Some(&round), ratings.round().as_ref(), "while the next singers get ready");
    assert!(ratings.rate(&song.id, "phone", Some(5), None));
    assert!(ratings.rate(&song.id, "phone", None, Some(2)));
    assert!(!ratings.rate("another", "phone", Some(1), None));

    ratings.stage_changed(Countdown);
    assert_eq!(None, ratings.round());
    ratings.stage_changed(Playing);
    ratings.song_sung(&song, true);
    assert_ne!(round.id, ratings.round().unwrap().id, "asked again");

    let ratings = open(&folder);
    let mine = ratings.of(&song.id, "phone").unwrap();
    assert_eq!((Some(5), Some(2)), (mine.liked, mine.accuracy));
    assert_eq!(1, ratings.summary_of(&song.id).unwrap().count);
    assert_eq!(1, ratings.summaries().len());
}

#[test]
fn after_the_evening_nobody_is_asked_about_its_last_song() {
    let folder = tempfile::tempdir().unwrap();
    let (ratings, song) = (open(&folder), song("a"));
    ratings.song_sung(&song, true);
    assert!(ratings.rate(&song.id, "phone", Some(5), None));
    ratings.evening_ended();
    ratings.stage_changed(Score);
    ratings.stage_changed(Loaded);
    assert_eq!(None, ratings.round());
    assert!(!ratings.rate(&song.id, "phone", Some(1), None), "a late tap");
    assert_eq!(Some(5), ratings.of(&song.id, "phone").unwrap().liked, "the stars stay");
    ratings.song_sung(&song, true);
    assert!(ratings.round().is_some(), "the next evening's songs are asked about");
}

#[test]
fn ratings_follow_a_song_whose_folder_moved() {
    let folder = tempfile::tempdir().unwrap();
    let (ratings, before, after) = (open(&folder), song("a"), song("b"));
    ratings.song_sung(&before, true);
    ratings.rate(&before.id, "phone", Some(4), None);
    assert!(!ratings.library_changed(std::slice::from_ref(&before)));
    assert!(ratings.library_changed(std::slice::from_ref(&after)));
    assert!(ratings.of(&after.id, "phone").is_some());
    assert!(open(&folder).of(&after.id, "phone").is_some(), "in the database too");
}
