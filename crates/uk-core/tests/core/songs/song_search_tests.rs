use uk_core::songs::{Song, SongQuery, SongSearch, allowed_typos, distance, fold};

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
