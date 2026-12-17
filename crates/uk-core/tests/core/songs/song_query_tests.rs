use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

use crate::set;
use uk_core::songs::{RatingSummaries, RatingSummary, Song, SongOrder, SongQuery, SongSort};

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

// Not from C#: `SongOrder` keeps the order between queries.

/// Beautiful Day and Roxanne both liked 4.5 (by 4 and 2 phones), Lovefool 2 without an accuracy answer; nobody rated
/// 99 Luftballons.
fn rated() -> RatingSummaries {
    let of = |count, liked, accuracy| RatingSummary { count, liked: Some(liked), accuracy };
    Arc::new(HashMap::from([
        ("a::Roxanne".to_owned(), of(2, 4.5, Some(3.0))),
        ("b::Lovefool".to_owned(), of(1, 2.0, None)),
        ("usdb::Beautiful Day".to_owned(), of(4, 4.5, Some(1.5))),
    ]))
}

fn by_rating(sort_by: SongSort, descending: bool) -> Vec<String> {
    let query = SongQuery { ratings: rated(), sort_by, descending, ..query() };
    let sorted = titles(query.clone());
    let songs = Arc::new(songs().to_vec());
    let kept = SongOrder::default().apply(&query, &songs, label).into_iter().map(|s| s.title.clone()).collect::<Vec<_>>();
    assert_eq!(sorted, kept);
    sorted
}

#[test]
fn apply_sort_by_liked_lowest_first_equal_by_more_ratings_unrated_last() {
    assert_eq!(vec!["Lovefool", "Beautiful Day", "Roxanne", "99 Luftballons"], by_rating(SongSort::Liked, false));
}

#[test]
fn apply_sort_by_liked_descending_best_first_unrated_still_last() {
    // Unrated songs never come first: thousands of them would hide the rated ones in both directions.
    assert_eq!(vec!["Beautiful Day", "Roxanne", "Lovefool", "99 Luftballons"], by_rating(SongSort::Liked, true));
}

#[test]
fn apply_sort_by_accuracy_songs_without_an_accuracy_answer_last() {
    assert_eq!(vec!["Beautiful Day", "Roxanne", "Lovefool", "99 Luftballons"], by_rating(SongSort::Accuracy, false));
}

#[test]
fn apply_sort_by_ratings_descending_most_rated_first() {
    assert_eq!(vec!["Beautiful Day", "Roxanne", "Lovefool", "99 Luftballons"], by_rating(SongSort::Ratings, true));
}

/// Songs with many equal values, so that every tie break is needed.
fn many_songs() -> Arc<Vec<Song>> {
    let pick = |i: usize, values: &[&str]| values[i % values.len()].to_owned();
    let song = |i: usize| Song {
        id: i.to_string(),
        source_id: pick(i / 2, &["a", "b", "usdb"]),
        artist: pick(i * 7, &["ABBA", "abba", "Queen", "Łona", "Toto"]),
        title: format!("{} {}", pick(i * 5, &["Waterloo", "Africa", "roxanne"]), i % 11),
        year: (!i.is_multiple_of(4)).then_some(1970 + (i % 9) as i32),
        language: (!i.is_multiple_of(3)).then(|| pick(i, &["English", "german"])),
        genre: i.is_multiple_of(5).then(|| pick(i, &["Pop", "Rock, Pop"])),
        edition: i.is_multiple_of(6).then(|| pick(i, &["SingStar", "Solo"])),
        creator: i.is_multiple_of(7).then(|| pick(i, &["x", "Y"])),
        tags: i.is_multiple_of(8).then(|| pick(i / 8, &["Draft", "party"])),
        usdb_views: i.is_multiple_of(2).then_some((i % 13) as i32 * 100),
        bpm: 200.0 + (i % 10) as f64,
        ..Song::default()
    };
    Arc::new((0..300).map(song).collect())
}

#[test]
fn a_kept_order_gives_the_same_songs_as_sorting_every_time() {
    use SongSort::{Artist, Bpm, Creator, Edition, Genre, Language, Rating, Source, Tags, Title, Year};
    let songs = many_songs();
    let mut order = SongOrder::default();
    let mut listed = 0;
    for sort_by in [Artist, Title, Year, Language, Source, Rating, Genre, Edition, Creator, Bpm, Tags] {
        for descending in [false, true] {
            // The last one finds few songs, and more with a typo.
            for search in ["", "abba", "queen afr", "roxane 7"] {
                let query = SongQuery { search: search.into(), sort_by, descending, ..query() };
                let ids = |found: Vec<&Song>| found.into_iter().map(|s| s.id.clone()).collect::<Vec<_>>();
                let kept = ids(order.apply(&query, &songs, label));
                assert_eq!(ids(query.apply(&songs, label)), kept, "{sort_by:?} {descending} {search}");
                assert!(!kept.is_empty(), "{search}");
                listed += kept.len();
            }
        }
    }
    assert!(listed > 300 * 22);
}

#[test]
fn a_kept_order_notices_other_songs_and_renamed_sources() {
    let songs = Arc::new(songs().to_vec());
    let mut order = SongOrder::default();
    let by_source = SongQuery { sort_by: SongSort::Source, ..query() };
    let first = |found: Vec<&Song>| found[0].title.clone();

    assert_eq!("Lovefool", first(order.apply(&by_source, &songs, label)));
    let renamed = |id: &str| if id == "a" { "A".to_owned() } else { label(id) };
    assert_eq!("Roxanne", first(order.apply(&by_source, &songs, renamed)));

    let fewer = Arc::new(songs[1..].to_vec());
    assert_eq!(3, order.apply(&by_source, &fewer, label).len());
    assert_eq!("99 Luftballons", first(order.apply(&query(), &fewer, label)));
    assert!(order.apply(&query(), &Arc::default(), label).is_empty());
}

#[test]
fn a_kept_order_does_not_ask_for_labels_it_does_not_need() {
    let songs = many_songs();
    let asked = Cell::new(0);
    let count = |id: &str| {
        asked.set(asked.get() + 1);
        label(id)
    };
    let mut order = SongOrder::default();

    order.apply(&query(), &songs, count);
    assert_eq!(0, asked.get());
    order.apply(&SongQuery { sort_by: SongSort::Source, ..query() }, &songs, count);
    assert_eq!(3, asked.get(), "once per source");
}
