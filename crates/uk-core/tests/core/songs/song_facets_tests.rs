use std::sync::Arc;

use crate::set;
use uk_core::songs::{SearchScope, Song, SongFacets, SongIds, SongQuery};

fn song(title: &str, source: &str, language: &str, genre: &str, views: Option<i32>) -> Song {
    Song {
        id: format!("{source}::{title}"),
        source_id: source.into(),
        title: title.into(),
        artist: "A".into(),
        bpm: 300.0,
        language: Some(language.into()),
        genre: Some(genre.into()),
        usdb_views: views,
        ..Song::default()
    }
}

fn songs() -> [Song; 4] {
    [
        song("One", "a", "English, French", "Pop, Rock", Some(2500)),
        song("Two", "a", "French", "Chanson", None),
        song("Three", "b", "German", "Rock", Some(600)),
        song("Four", "usdb", "English", "Pop", Some(150)),
    ]
}

fn ids(ids: &[&str]) -> SongIds {
    Arc::new(set(ids))
}

fn language(name: &str) -> SongQuery {
    SongQuery { language: Some(name.into()), ..SongQuery::default() }
}

#[test]
fn no_filters_counts_every_entry_of_every_list() {
    let f = SongFacets::of(&songs(), &SongQuery::default());

    assert_eq!(Some(2), f.languages.get("English"));
    assert_eq!(Some(2), f.languages.get("french")); // ignoring case
    assert_eq!(Some(1), f.languages.get("German"));
    assert_eq!(4, f.language_total);
    assert_eq!(Some(2), f.genres.get("Rock"));
    assert_eq!((1, 1, 1), (f.stars[&4], f.stars[&2], f.stars[&1]));
    assert_eq!(2, f.sources["a"]);
}

#[test]
fn a_filter_does_not_narrow_its_own_counts_but_the_others() {
    // Language = French: the language list still shows all languages (switching is possible),
    // genres and sources only count French songs.
    let f = SongFacets::of(&songs(), &language("French"));

    assert_eq!(Some(2), f.languages.get("English"));
    assert_eq!(4, f.language_total); // "Language" = no language filter: all 4
    assert_eq!(Some(1), f.genres.get("Rock")); // "One" only — "Three" is German
    assert_eq!(2, f.genre_total);
    assert_eq!(2, f.sources["a"]);
    assert!(!f.sources.contains_key("b"));
}

#[test]
fn search_narrows_every_facet() {
    let f = SongFacets::of(&songs(), &SongQuery { search: "t".into(), ..SongQuery::default() }); // Two, Three

    assert_eq!(2, f.language_total);
    assert_eq!(Some(1), f.languages.get("French"));
    assert_eq!(None, f.languages.get("English"));
}

#[test]
fn search_counts_only_matches_in_its_field() {
    // Every song is by "A"; of the titles only Two and Three have a "t".
    for (search, search_in, expected) in
        [("a", SearchScope::Artist, 4), ("a", SearchScope::Title, 0), ("t", SearchScope::Title, 2), ("t", SearchScope::Artist, 0)]
    {
        let query = SongQuery { search: search.into(), search_in, ..SongQuery::default() };
        assert_eq!(expected, SongFacets::of(&songs(), &query).language_total, "{search} in {search_in:?}");
    }
}

#[test]
fn counts_match_what_the_filter_would_show() {
    let songs = songs();
    let q = SongQuery { genre: Some("Pop".into()), stars: Some(4), ..SongQuery::default() };
    let f = SongFacets::of(&songs, &q);

    for (name, count) in f.languages.iter() {
        let narrowed = SongQuery { language: Some(name.into()), ..q.clone() };
        assert_eq!(count, narrowed.apply(&songs, str::to_owned).len(), "{name}");
    }
}

/// Not in C#: the decades, and all filters at once.
#[test]
fn decades_are_counted_and_all_filters_work_together() {
    let year = |song: Song, year| Song { year, ..song };
    let songs = [
        year(song("One", "a", "English, Korean", "Pop", None), Some(1980)),
        year(song("Two", "a", "Korean", "Pop, Rock", None), Some(1989)),
        year(song("Three", "a", "English", "Rock", None), Some(1990)),
        year(song("Four", "b", "Korean", "Pop", None), None),
        year(song("Five", "a", " , ", "", None), Some(0)),
    ];

    let all = SongFacets::of(&songs, &SongQuery::default());
    assert_eq!(vec![(&1980, &2), (&1990, &1)], all.decades.iter().collect::<Vec<_>>(), "no year is no decade");
    assert_eq!(5, all.decade_total);
    assert_eq!((Some(2), Some(3)), (all.languages.get("English"), all.languages.get("Korean")), "a song counts for each");
    assert_eq!(2, all.languages.iter().count(), "nothing empty is offered");

    let query = SongQuery { decade: Some(1980), genre: Some("Pop".into()), ..language("Korean") };
    let titles: Vec<&str> = query.apply(&songs, str::to_owned).into_iter().map(|s| s.title.as_str()).collect();
    assert_eq!(["One", "Two"], titles[..]);
    let f = SongFacets::of(&songs, &query);
    assert_eq!((Some(1), Some(2)), (f.languages.get("English"), f.languages.get("Korean")));
    assert_eq!((Some(2), Some(1)), (f.genres.get("Pop"), f.genres.get("Rock")));
    assert_eq!((Some(&2), None, 3), (f.decades.get(&1980), f.decades.get(&1990), f.decade_total));
    assert_eq!((Some(&2), None), (f.sources.get("a"), f.sources.get("b")));
    let too_much = SongQuery { search: "one".into(), decade: Some(1990), ..SongQuery::default() };
    assert!(too_much.apply(&songs, str::to_owned).is_empty());
}

#[test]
fn favourites_are_counted_under_the_other_filters() {
    let q = SongQuery { favourite_ids: ids(&["a::One", "a::Two", "usdb::Four"]), ..language("English") };

    assert_eq!(2, SongFacets::of(&songs(), &q).favourites); // One and Four are English; Two is French only
}

#[test]
fn hidden_songs_are_not_counted() {
    let f = SongFacets::of(&songs(), &SongQuery { hidden: ids(&["a::One"]), ..SongQuery::default() });
    assert_eq!(Some(1), f.languages.get("English"));
    assert_eq!(3, f.language_total);
}

#[test]
fn broken_are_counted_under_the_other_filters() {
    let q = SongQuery { broken_ids: ids(&["a::One", "a::Two", "b::Three"]), ..language("French") };
    assert_eq!(2, SongFacets::of(&songs(), &q).broken); // One and Two list French
}

#[test]
fn blacklisted_are_counted_under_the_other_filters() {
    let q = SongQuery { blacklisted_ids: ids(&["a::One", "b::Three"]), ..language("French") };
    assert_eq!(1, SongFacets::of(&songs(), &q).blacklisted); // only One lists French
}

#[test]
fn duets_are_counted_under_the_other_filters() {
    let songs = songs().map(|s| Song { is_duet: s.title == "One" || s.title == "Three", ..s });
    assert_eq!(1, SongFacets::of(&songs, &language("German")).duets); // Three is German
}

#[test]
fn tags_are_counted_under_the_other_filters_and_filter_the_others() {
    let songs = [
        Song { tags: Some("Draft, Christmas".into()), ..song("One", "a", "English", "Pop", None) },
        Song { tags: Some("christmas".into()), ..song("Two", "a", "English", "Rock", None) },
        song("Three", "a", "German", "Pop", None),
    ];

    let all = SongFacets::of(&songs, &language("English"));
    assert_eq!(Some(2), all.tags.get("Christmas"));
    assert_eq!(Some(1), all.tags.get("Draft"));
    assert_eq!(2, all.tag_total); // songs, not tags: "Three" is German

    let drafts = SongFacets::of(&songs, &SongQuery { tag: Some("Draft".into()), ..SongQuery::default() });
    assert_eq!(Some(1), drafts.genres.get("Pop"));
    assert_eq!(None, drafts.genres.get("Rock"));
    assert_eq!(3, drafts.tag_total); // its own filter does not narrow it
    assert_eq!(1, drafts.language_total);
}
