use crate::set;
use uk_core::songbook::{SongbookCatalog, SongbookEntry};
use uk_core::songs::Song;

fn song(title: &str, artist: &str, language: Option<&str>, genre: Option<&str>) -> Song {
    Song {
        id: format!("x::{title}"),
        source_id: "x".into(),
        title: title.into(),
        artist: artist.into(),
        bpm: 300.0,
        language: language.map(str::to_owned),
        genre: genre.map(str::to_owned),
        ..Song::default()
    }
}

fn build(songs: &[Song]) -> SongbookCatalog {
    SongbookCatalog::build(songs, &set(&[]))
}

fn by_artist<'a>(c: &'a SongbookCatalog, artist: &str) -> &'a SongbookEntry {
    c.songs.iter().find(|e| e.artist == artist).unwrap()
}

fn titles(c: &SongbookCatalog) -> Vec<&str> {
    c.songs.iter().map(|e| e.title.as_str()).collect()
}

#[test]
fn lists_each_language_and_genre_once_and_references_them_by_index() {
    let c =
        build(&[song("B", "Zed", Some("english, French"), Some("Pop, Rock")), song("A", "Abba", Some("English"), Some("Pop"))]);

    assert_eq!(vec!["English", "French"], c.languages);
    assert_eq!(vec!["Pop", "Rock"], c.genres);
    assert_eq!(vec![0, 1], by_artist(&c, "Zed").languages);
    assert_eq!(vec![0, 1], by_artist(&c, "Zed").genres);
    assert_eq!(vec![0], by_artist(&c, "Abba").languages); // "english" and "English": one entry
}

#[test]
fn sorted_by_artist_then_title() {
    let c = build(&[song("Z", "beta", None, None), song("B", "Alpha", None, None), song("A", "alpha", None, None)]);

    assert_eq!(vec!["A", "B", "Z"], titles(&c));
}

#[test]
fn carries_stars_usdb_and_known_youtube_ids() {
    let c = build(&[
        Song { usdb_views: Some(2500), usdb_id: Some(7), ..song("A", "X", None, None) },
        Song { youtube_id: Some("dQw4w9WgXcQ".into()), ..song("B", "X", None, None) },
    ]);

    let [usdb, local] = &c.songs[..] else { panic!("two songs") };
    assert_eq!((4, true, None), (usdb.stars, usdb.usdb, usdb.youtube_id.as_deref()));
    assert_eq!((0, false, Some("dQw4w9WgXcQ")), (local.stars, local.usdb, local.youtube_id.as_deref()));
}

#[test]
fn not_offered_songs_are_left_out_and_their_languages_with_them() {
    // Broken songs and songs that could not be loaded: guests must not request what will not play well.
    let songs = [song("Good", "A", Some("English"), Some("Pop")), song("Broken", "B", Some("French"), Some("Chanson"))];
    let c = SongbookCatalog::build(&songs, &set(&["x::Broken"]));

    assert_eq!(vec!["Good"], titles(&c));
    assert_eq!(vec!["English"], c.languages);
}

#[test]
fn duets_are_marked() {
    let c = build(&[song("Solo", "A", None, None), Song { is_duet: true, ..song("Shallow [DUET]", "B", None, None) }]);
    assert!(!by_artist(&c, "A").duet);
    assert!(by_artist(&c, "B").duet);
}
