use std::collections::HashMap;

use uk_core::localization::{TextTable, placeholders_match, pseudo};

fn texts(entries: &[(&str, &str)]) -> HashMap<String, String> {
    entries.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

fn table(translated: Option<&[(&str, &str)]>) -> TextTable {
    TextTable::new(texts(&[("a", "Songs"), ("b", "{0:N0} songs")]), translated.map(texts))
}

#[test]
fn translated_wins() {
    assert_eq!("Chansons", table(Some(&[("a", "Chansons")])).get("a"));
}

#[test]
fn missing_falls_back_to_english() {
    assert_eq!("{0:N0} songs", table(Some(&[])).get("b"));
}

#[test]
fn empty_translation_falls_back_to_english() {
    assert_eq!("Songs", table(Some(&[("a", "  ")])).get("a"));
}

#[test]
fn unknown_key_is_shown_so_it_gets_noticed() {
    assert_eq!("⟦nope⟧", table(None).get("nope"));
}

#[test]
fn pseudo_is_longer_accented_and_bracketed_placeholders_kept() {
    const ENGLISH: &str = "{0:N0} songs found";
    let p = pseudo(ENGLISH);
    assert!(p.starts_with('['));
    assert!(p.ends_with(']'));
    assert!(p.contains("{0:N0}"));
    assert!(!p.contains("songs"));
    assert!(p.chars().count() as f64 >= ENGLISH.len() as f64 * 1.3);
}

#[test]
fn placeholders_same_set_ok() {
    assert!(placeholders_match("{0} of {1:N0}", "{1:N0} sur {0}"));
}

#[test]
fn placeholders_different_not_ok() {
    for (english, translated) in [("{0} of {1}", "{0} sur"), ("{0} songs", "{0} {2} chansons")] {
        assert!(!placeholders_match(english, translated), "{english} / {translated}");
    }
}

/// Not in C#'s tests: a placeholder that lost its closing brace.
#[test]
fn damaged_placeholders_do_not_match() {
    assert!(!placeholders_match("{0} of {1}", "{0 of {1}"));
    assert_eq!("[{abc ~~]", pseudo("{abc"));
}
