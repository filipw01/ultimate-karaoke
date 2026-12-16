use uk_core::songs::value_list::{self, GENRE_SEPARATORS, LANGUAGE_SEPARATORS, TAG_SEPARATORS};

fn split<'a>(text: impl Into<Option<&'a str>>, separators: &'a [char]) -> Vec<&'a str> {
    value_list::split(text.into(), separators).collect()
}

#[test]
fn languages_split_on_usdb_syncer_separators() {
    let cases: [(Option<&str>, &[&str]); 6] = [
        (Some("French, English"), &["French", "English"]),
        (Some("Chinese (romanized), French"), &["Chinese (romanized)", "French"]),
        (Some("English;German / Dutch|Danish"), &["English", "German", "Dutch", "Danish"]),
        (Some(" English ,, "), &["English"]),
        (Some(""), &[]),
        (None, &[]),
    ];
    for (text, expected) in cases {
        assert_eq!(expected, split(text, LANGUAGE_SEPARATORS), "{text:?}");
    }
}

#[test]
fn genres_split_on_comma_only() {
    // "R&B/Soul" is one genre name; usdb_syncer splits genres on commas only.
    assert_eq!(vec!["R&B/Soul", "Pop"], split("R&B/Soul, Pop", GENRE_SEPARATORS));
}

#[test]
fn contains_matches_whole_entries_ignoring_case() {
    for (text, expected) in [
        (Some("French"), true),
        (Some("French, English"), true),
        (Some("English, French"), true),
        (Some("Chinese (romanized), French"), true),
        (Some("english, FRENCH"), true),
        (Some("German, Suisse German"), false),
        (Some("Frenchy"), false),
        (None, false),
    ] {
        assert_eq!(expected, value_list::contains(text, "French", LANGUAGE_SEPARATORS), "{text:?}");
    }
}

#[test]
fn contains_romanized_is_its_own_entry() {
    assert!(!value_list::contains(Some("Chinese (romanized)"), "Chinese", LANGUAGE_SEPARATORS));
    assert!(value_list::contains(Some("Chinese (romanized), English"), "Chinese (romanized)", LANGUAGE_SEPARATORS));
}

#[test]
fn distinct_one_entry_per_value_sorted_ignoring_case() {
    let texts =
        [Some("French, English"), Some("English, French"), Some("english"), Some("Chinese (romanized), French"), None, Some("")];

    assert_eq!(vec!["Chinese (romanized)", "English", "French"], value_list::distinct(texts, LANGUAGE_SEPARATORS));
}

#[test]
fn tags_split_on_comma_and_match_ignoring_case() {
    assert_eq!(vec!["Draft", "Rock & Roll", "Party/Dance"], split("Draft, Rock & Roll ,Party/Dance", TAG_SEPARATORS));
    assert!(value_list::contains(Some("Draft, Christmas"), "christmas", TAG_SEPARATORS));
}
