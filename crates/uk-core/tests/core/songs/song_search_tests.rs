use std::sync::Arc;

use uk_core::songs::SearchScope::{All, Artist, Title};
use uk_core::songs::{SearchScope, Song, SongOrder, SongQuery, SongSearch, SongSort, allowed_typos, distance, fold};

fn song(title: &str, artist: &str) -> Song {
    Song {
        id: format!("t::{title}"),
        source_id: "t".into(),
        title: title.into(),
        artist: artist.into(),
        bpm: 300.0,
        ..Song::default()
    }
}

fn bohemian() -> Song {
    song("Bohemian Rhapsody", "Queen")
}

fn found(library: &[Song], search: &str) -> Vec<String> {
    let query = SongQuery { search: search.into(), ..SongQuery::default() };
    query.apply(library, |_| String::new()).into_iter().map(|s| s.title.clone()).collect()
}

#[test]
fn matches_forgives_accents_punctuation_and_order() {
    let halo = song("Halo", "Beyoncé");
    let ace = song("Ace of Spades", "Motörhead");
    let dont_stop = song("Don't Stop Me Now", "Queen");
    let thunder = song("Thunderstruck", "AC/DC");
    let simon = song("The Boxer", "Simon & Garfunkel");
    let strasse = song("Straße der Sehnsucht", "Anna");
    let bohemian = bohemian();
    for (query, song) in [
        ("beyonce", &halo), // accents
        ("BEYONCÉ", &halo),
        ("motorhead", &ace),
        ("strasse", &strasse),
        ("dont stop", &dont_stop), // punctuation
        ("acdc", &thunder),
        ("ac dc", &thunder),
        ("simon and garfunkel", &simon), // & = and
        ("queen bohemian", &bohemian),   // words in any order, across artist and title
        ("rhapsody queen", &bohemian),
        ("queen bohem", &bohemian), // the last word while still typing
    ] {
        assert!(SongSearch::new(query).matches(song), "{query}");
    }
}

#[test]
fn matches_only_in_the_chosen_field() {
    for (query, scope, expected) in [
        ("queen", Artist, true),
        ("queen", Title, false),
        ("rhapsody", Title, true),
        ("rhapsody", Artist, false),
        ("rhapsody bohemian", Title, true), // any order inside the field
        ("queen bohemian", Title, false),   // every word in the chosen field
        ("queen bohemian", Artist, false),
        ("queen bohemian", All, true),
    ] {
        assert_eq!(expected, SongSearch::new(query).only_in(scope).matches(&bohemian()), "{query} in {scope:?}");
    }
}

#[test]
fn matches_forgives_accents_punctuation_and_order_in_the_chosen_field() {
    let dont_stop = song("Don't Stop Me Now", "Queen");
    let thunder = song("Thunderstruck", "AC/DC");
    for (query, scope, song) in [
        ("beyonce", Artist, &song("Halo", "Beyoncé")), // accents
        ("motorhead", Artist, &song("Ace of Spades", "Motörhead")),
        ("acdc", Artist, &thunder),                                               // punctuation
        ("simon and garfunkel", Artist, &song("The Boxer", "Simon & Garfunkel")), // & = and
        ("strasse", Title, &song("Straße der Sehnsucht", "Anna")),
        ("dont stop", Title, &dont_stop),
        ("now dont", Title, &dont_stop), // any order
        ("thunderst", Title, &thunder),  // still typing
    ] {
        assert!(SongSearch::new(query).only_in(scope).matches(song), "{query} in {scope:?}");
    }
}

#[test]
fn matches_similar_forgives_typos_in_the_chosen_field_only() {
    let ace = song("Ace of Spades", "Motörhead");
    let similar = |query: &str, scope, song: &Song| SongSearch::new(query).only_in(scope).matches_similar(song);
    assert!(similar("bohemain", Title, &bohemian()));
    assert!(!similar("bohemain", Artist, &bohemian()));
    assert!(similar("qeen", Artist, &bohemian()));
    assert!(!similar("qeen", Title, &bohemian()));
    assert!(similar("motrhead", Artist, &ace), "accent and a typo");
    assert!(!similar("motrhead", Title, &ace));
}

#[test]
fn query_search_in_lists_only_that_field_typo_matches_too() {
    let library = [bohemian(), song("Killer Queen", "Queen"), song("Queen of the Night", "Whitney Houston")];
    let titles = |search: &str, search_in: SearchScope| -> Vec<String> {
        let query = SongQuery { search: search.into(), search_in, ..SongQuery::default() };
        query.apply(&library, |_| String::new()).into_iter().map(|s| s.title.clone()).collect()
    };
    assert_eq!(["Bohemian Rhapsody", "Killer Queen", "Queen of the Night"], titles("queen", All)[..]);
    assert_eq!(["Bohemian Rhapsody", "Killer Queen"], titles("queen", Artist)[..]);
    assert_eq!(["Queen of the Night", "Killer Queen"], titles("queen", Title)[..], "one that starts with it first");
    // A typo: nothing found plainly, so the songs that match with one are listed, still only in that field.
    assert_eq!(["Bohemian Rhapsody", "Killer Queen"], titles("qeen", Artist)[..]);
    assert_eq!(["Killer Queen", "Queen of the Night"], titles("qeen", Title)[..]);
}

#[test]
fn matches_every_word_must_appear() {
    assert!(!SongSearch::new("queen thunder").matches(&bohemian()));
    assert!(SongSearch::new("").matches(&bohemian()));
}

#[test]
fn matches_similar_forgives_typos() {
    for query in [
        "bohemain",           // swapped letters
        "rhapsodie",          // one wrong
        "rapsody",            // one missing
        "bohemian rhapsodyy", // one extra
        "bohemain rapsody",   // a typo in each word
    ] {
        assert!(!SongSearch::new(query).matches(&bohemian()), "{query}");
        assert!(SongSearch::new(query).matches_similar(&bohemian()), "{query}");
    }
}

#[test]
fn matches_similar_short_words_must_be_exact() {
    // "love" is not "live": up to 3 letters no typo, 4 letters one — "lov" stays exact.
    assert!(!SongSearch::new("lvie").matches_similar(&song("Ice", "X")));
    assert!(!SongSearch::new("liv").matches_similar(&song("Love", "X")));
    assert_eq!(0, allowed_typos(3));
    assert_eq!(1, allowed_typos(4));
    assert_eq!(2, allowed_typos(8));
}

#[test]
fn query_typo_matches_only_when_few_found() {
    let library = [bohemian(), song("Don't Stop Me Now", "Queen"), song("Live Forever", "Oasis")];
    // "bohemain" finds nothing plainly → the typo match is added.
    assert_eq!(vec!["Bohemian Rhapsody"], found(&library, "bohemain"));

    // Plenty of plain matches → no typo matches mixed in.
    let mut many: Vec<Song> = (1..=SongQuery::SIMILAR_BELOW).map(|i| song(&format!("Live {i}"), "Band")).collect();
    many.push(song("Lime", "Band"));
    assert!(!found(&many, "live").contains(&"Lime".to_owned()));
}

#[test]
fn distance_counts_typing_steps() {
    for (a, b, expected) in [("kitten", "sitting", 3), ("bohemain", "bohemian", 1), ("abc", "abc", 0)] {
        assert_eq!(expected, distance(a, b, 3), "{a} / {b}");
    }
}

/// Not in C#, where the letters after "į" in the table are off by one ("ž" became "o"): see PORTING.md.
#[test]
fn fold_gives_the_plain_letter_of_every_alphabet_with_accents() {
    for (text, folded) in [
        ("Žižek Škoda Ťok Ňufík", "zizek skoda tok nufik"),
        ("Zażółć gęślą jaźń", "zazolc gesla jazn"),
        ("Őrült Ŵyn Ưu Ếch", "orult wyn uu ech"),
        ("İstanbul ışık", "istanbul isik"),
        ("e\u{301}te\u{301}", "ete"),
        ("Кино 日本 2²", "кино 日本 2 "),
    ] {
        assert_eq!(folded, fold(text), "{text}");
    }
}

/// Not in C#: the prepared title is kept with the song and must not outlive a new title.
#[test]
fn matches_follows_a_changed_title() {
    let before = bohemian();
    assert!(SongSearch::new("bohemian").matches(&before));

    let after = Song { title: "Radio Ga Ga".into(), ..before };
    assert!(!SongSearch::new("bohemian").matches(&after));
    assert!(SongSearch::new("radio").matches(&after));
}

/// Not in C#. The songbook's phone pages are tested with the same table (packages/sofa/test/song-search.test.ts).
#[test]
fn the_best_hits_come_first() {
    let table = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/song-search.json");
    let table: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(table).unwrap()).unwrap();
    let text = |value: &serde_json::Value| value.as_str().unwrap().to_owned();
    let name = |s: &Song| format!("{} – {}", s.artist, s.title);
    let songs = table["songs"].as_array().unwrap().iter().map(|s| song(&text(&s["title"]), &text(&s["artist"])));
    let library: Arc<Vec<Song>> = Arc::new(songs.collect());
    let mut order = SongOrder::default();
    for case in table["searches"].as_array().unwrap() {
        let search_in = match case["in"].as_str() {
            Some("title") => Title,
            Some("artist") => Artist,
            _ => All,
        };
        let expected: Vec<String> = case["found"].as_array().unwrap().iter().map(text).collect();
        let query = SongQuery { search: text(&case["search"]), search_in, ..SongQuery::default() };
        let found: Vec<String> = query.apply(&library, str::to_owned).into_iter().map(name).collect();
        assert_eq!(expected, found, "{case}");
        let found: Vec<String> = order.apply(&query, &library, str::to_owned).into_iter().map(name).collect();
        assert_eq!(expected, found, "again {case}");
    }
}

#[test]
fn the_chosen_sort_stays_inside_the_same_hit() {
    let year = |title: &str, year| Song { year: Some(year), ..song(title, "Band") };
    let library =
        [year("Glove", 2020), year("Love Story", 1970), year("Crazy Love", 2010), year("Love Hurts", 1975), year("Love", 1960)];
    let query = SongQuery { search: "love".into(), sort_by: SongSort::Year, descending: true, ..SongQuery::default() };
    let titles: Vec<&str> = query.apply(&library, str::to_owned).into_iter().map(|s| s.title.as_str()).collect();
    assert_eq!(["Love", "Love Hurts", "Love Story", "Crazy Love", "Glove"], titles[..]);
}
