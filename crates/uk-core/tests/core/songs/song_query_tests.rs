use std::sync::Arc;

use crate::set;
use uk_core::songs::{Song, SongQuery, SongSort};

fn label(source_id: &str) -> String {
    match source_id {
        "a" => "Party Folder",
        "b" => "Classics",
        "usdb" => "USDB",
        _ => unreachable!(),
    }
    .to_owned()
}

fn song(title: &str, artist: &str, source: &str) -> Song {
    Song {
        id: format!("{source}::{title}"),
        source_id: source.into(),
        title: title.into(),
        artist: artist.into(),
        bpm: 300.0,
        ..Song::default()
    }
}

fn songs() -> [Song; 4] {
    let details = |year, language: &str, genre: &str, usdb_views, song| Song {
        year: Some(year),
        language: Some(language.into()),
        genre: Some(genre.into()),
        usdb_views,
        ..song
    };
    [
        details(1978, "English", "Rock", None, song("Roxanne", "The Police", "a")),
        details(1996, "English", "Pop", None, song("Lovefool", "The Cardigans", "b")),
        details(2000, "English", "Pop", Some(2500), song("Beautiful Day", "U2", "usdb")),
        details(1983, "German", "Pop", Some(600), song("99 Luftballons", "Nena", "usdb")),
    ]
}

fn titles(q: SongQuery) -> Vec<String> {
    titles_in(&songs(), q)
}

fn titles_in(songs: &[Song], q: SongQuery) -> Vec<String> {
    q.apply(songs, label).into_iter().map(|s| s.title.clone()).collect()
}

fn query() -> SongQuery {
    SongQuery::default()
}

#[test]
fn apply_no_filter_returns_all_sorted_by_artist() {
    assert_eq!(vec!["99 Luftballons", "Lovefool", "Roxanne", "Beautiful Day"], titles(query()));
}

#[test]
fn apply_source_ids_keeps_only_those_sources() {
    assert_eq!(vec!["99 Luftballons", "Beautiful Day"], titles(SongQuery { source_ids: Some(set(&["usdb"])), ..query() }));
}

#[test]
fn apply_several_source_ids_keeps_all_of_them() {
    assert_eq!(vec!["Lovefool", "Roxanne"], titles(SongQuery { source_ids: Some(set(&["a", "b"])), ..query() }));
}

#[test]
fn apply_sort_by_source_orders_by_label_then_artist() {
    // Classics (b) < Party Folder (a) < USDB; within USDB: Nena before U2.
    let q = SongQuery { sort_by: SongSort::Source, ..query() };
    assert_eq!(vec!["Lovefool", "Roxanne", "99 Luftballons", "Beautiful Day"], titles(q));
}

#[test]
fn apply_sort_by_source_descending_reverses_sources_but_keeps_artist_ascending() {
    let q = SongQuery { sort_by: SongSort::Source, descending: true, ..query() };
    assert_eq!(vec!["99 Luftballons", "Beautiful Day", "Roxanne", "Lovefool"], titles(q));
}

#[test]
fn apply_search_language_genre_and_source_combine() {
    let q = SongQuery {
        search: "a".into(),
        language: Some("english".into()),
        genre: Some("Pop".into()),
        source_ids: Some(set(&["usdb", "b"])),
        ..query()
    };

    assert_eq!(vec!["Lovefool", "Beautiful Day"], titles(q));
}

#[test]
fn apply_language_and_genre_match_one_entry_of_a_list() {
    let lists = |language: &str, genre: &str, song| Song { language: Some(language.into()), genre: Some(genre.into()), ..song };
    let songs = [
        lists("English, French", "Pop, Rock", song("Duo", "X", "a")),
        lists("French", "Chanson", song("Solo", "Y", "a")),
        lists("German, Suisse German", "Rock", song("Other", "Z", "a")),
    ];

    assert_eq!(vec!["Duo", "Solo"], titles_in(&songs, SongQuery { language: Some("french".into()), ..query() }));
    assert_eq!(vec!["Duo", "Other"], titles_in(&songs, SongQuery { genre: Some("Rock".into()), ..query() }));
}

#[test]
fn apply_sort_by_genre_and_bpm() {
    let songs = [
        Song { bpm: 120.0, genre: Some("Rock".into()), ..song("B", "X", "a") },
        Song { bpm: 300.0, genre: Some("Pop".into()), ..song("A", "Y", "a") },
        Song { bpm: 90.0, ..song("C", "Z", "a") },
    ];

    assert_eq!(vec!["C", "A", "B"], titles_in(&songs, SongQuery { sort_by: SongSort::Genre, ..query() }));
    assert_eq!(vec!["A", "B", "C"], titles_in(&songs, SongQuery { sort_by: SongSort::Bpm, descending: true, ..query() }));
}

#[test]
fn apply_sort_by_year_missing_year_first() {
    let songs = [
        Song { year: Some(2010), ..song("New", "X", "a") },
        song("None", "Y", "a"),
        Song { year: Some(1970), ..song("Old", "Z", "a") },
    ];

    assert_eq!(vec!["None", "Old", "New"], titles_in(&songs, SongQuery { sort_by: SongSort::Year, ..query() }));
}

#[test]
fn stars_from_usdb_views() {
    for (usdb_views, stars) in [
        (None, None),
        (Some(99), Some(0)),
        (Some(100), Some(1)),
        (Some(499), Some(1)),
        (Some(500), Some(2)),
        (Some(1000), Some(3)),
        (Some(2000), Some(4)),
    ] {
        assert_eq!(stars, Song { usdb_views, ..Song::default() }.stars(), "{usdb_views:?}");
    }
}

#[test]
fn apply_stars_keeps_exactly_that_rating_and_drops_unrated() {
    assert_eq!(vec!["99 Luftballons"], titles(SongQuery { stars: Some(2), ..query() }));
    assert_eq!(vec!["Beautiful Day"], titles(SongQuery { stars: Some(4), ..query() }));
    assert!(titles(SongQuery { stars: Some(1), ..query() }).is_empty());
}

#[test]
fn apply_sort_by_rating_orders_by_views_with_unrated_first() {
    let q = SongQuery { sort_by: SongSort::Rating, ..query() };
    assert_eq!(vec!["Lovefool", "Roxanne", "99 Luftballons", "Beautiful Day"], titles(q.clone()));
    assert_eq!(vec!["Beautiful Day", "99 Luftballons", "Lovefool", "Roxanne"], titles(SongQuery { descending: true, ..q }));
}

#[test]
fn apply_favourites_only_keeps_the_favourites() {
    let q = SongQuery { favourites_only: true, favourite_ids: Arc::new(set(&["a::Roxanne", "usdb::99 Luftballons"])), ..query() };
    assert_eq!(vec!["99 Luftballons", "Roxanne"], titles(q));
}

#[test]
fn apply_hidden_leaves_those_out() {
    // Broken songs with "Show broken songs" off.
    let found = titles(SongQuery { hidden: Arc::new(set(&["b::Lovefool"])), ..query() });
    assert!(!found.contains(&"Lovefool".to_owned()));
    assert_eq!(3, found.len());
}

#[test]
fn apply_broken_only_keeps_the_broken_songs() {
    let q = SongQuery { broken_only: true, broken_ids: Arc::new(set(&["b::Lovefool"])), ..query() };
    assert_eq!(vec!["Lovefool"], titles(q));
}

#[test]
fn apply_blacklisted_only_keeps_the_blacklisted_songs() {
    let q = SongQuery { blacklisted_only: true, blacklisted_ids: Arc::new(set(&["b::Lovefool"])), ..query() };
    assert_eq!(vec!["Lovefool"], titles(q));
}

#[test]
fn apply_duets_only_keeps_the_duets() {
    let songs = [song("Roxanne", "The Police", "a"), Song { is_duet: true, ..song("Shallow [DUET]", "Cooper & Gaga", "usdb") }];
    assert_eq!(vec!["Shallow [DUET]"], titles_in(&songs, SongQuery { duets_only: true, ..query() }));
}

#[test]
fn apply_tag_matches_one_entry_ignoring_case() {
    let songs = [
        Song { tags: Some("Draft, Party".into()), ..song("Draft", "A", "a") },
        Song { tags: Some("party".into()), ..song("Done", "A", "a") },
        song("Untagged", "A", "a"),
    ];

    let party = SongQuery { tag: Some("Party".into()), sort_by: SongSort::Title, ..query() };
    assert_eq!(vec!["Done", "Draft"], titles_in(&songs, party));
    assert_eq!(vec!["Draft"], titles_in(&songs, SongQuery { tag: Some("draft".into()), ..query() }));
}
