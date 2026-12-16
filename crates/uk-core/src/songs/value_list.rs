//! `#LANGUAGE`, `#GENRE` and `#TAGS` hold lists ("English, French", "Pop, Rock"). The library filters offer each value
//! once and match a song when the chosen value is one of its entries — as usdb_syncer does. Qualifiers stay part of
//! the value: "Chinese (romanized)" is its own entry.

use std::collections::HashSet;

use crate::casing::{case_key, cmp_ignore_case, eq_ignore_case};

/// usdb_syncer's language fix treats these as separators too.
pub const LANGUAGE_SEPARATORS: &[char] = &[',', ';', '/', '|'];

/// Genres split on commas only: "R&B/Soul" is one genre.
pub const GENRE_SEPARATORS: &[char] = &[','];

/// The format (1.1.0) separates `#TAGS` with commas.
pub const TAG_SEPARATORS: &[char] = GENRE_SEPARATORS;

/// The entries in their order, trimmed, without empty ones.
pub fn split<'a>(text: Option<&'a str>, separators: &'a [char]) -> impl Iterator<Item = &'a str> {
    text.unwrap_or_default().split(separators).map(str::trim).filter(|v| !v.is_empty())
}

/// Whether `value` is one of the entries, ignoring case. Does not allocate (filters 28,000 songs per keystroke).
pub fn contains(text: Option<&str>, value: &str, separators: &[char]) -> bool {
    let wanted = value.trim();
    text.is_some_and(|t| t.split(separators).any(|entry| eq_ignore_case(entry.trim(), wanted)))
}

/// Every value once (first spelling wins), sorted ignoring case — the filter drop-down.
pub fn distinct<'a>(texts: impl IntoIterator<Item = Option<&'a str>>, separators: &'a [char]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut values: Vec<String> = Vec::new();
    for text in texts {
        for v in split(text, separators) {
            if seen.insert(case_key(v)) {
                values.push(v.to_owned());
            }
        }
    }

    values.sort_by(|a, b| cmp_ignore_case(a, b));
    values
}
