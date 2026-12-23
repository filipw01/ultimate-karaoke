use std::collections::{BTreeMap, HashMap};

use serde::ser::{Serialize, Serializer};

use super::value_list::{self, GENRE_SEPARATORS, LANGUAGE_SEPARATORS, TAG_SEPARATORS};
use super::{Song, SongQuery, SongSearch};
use crate::casing::{case_key, cmp_ignore_case};

/// How many songs each filter entry would show — given the search and all the *other* filters (faceted search).
/// "French (1,812)" means: with this search, rating and source, picking French shows 1,812 songs. One pass over the
/// library; every song counts once per language / genre / tag it lists.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongFacets {
    pub languages: CountsByText,
    /// Songs, not entries: what "any language" would show. The same for the other totals.
    pub language_total: usize,
    pub genres: CountsByText,
    pub genre_total: usize,
    /// By [`Song::decade`].
    pub decades: BTreeMap<i32, usize>,
    pub decade_total: usize,
    pub tags: CountsByText,
    pub tag_total: usize,
    pub stars: BTreeMap<i32, usize>,
    pub stars_total: usize,
    /// By source id.
    pub sources: BTreeMap<String, usize>,
    pub sources_total: usize,
    pub favourites: usize,
    pub broken: usize,
    pub duets: usize,
    pub blacklisted: usize,
}

impl SongFacets {
    pub fn of(songs: &[Song], query: &SongQuery) -> Self {
        let search = SongSearch::new(&query.search).only_in(query.search_in);
        let mut f = Self::default();
        for s in songs {
            if query.is_hidden(s) || !search.matches(s) {
                continue;
            }

            let language = query.matches_language(s);
            let genre = query.matches_genre(s);
            let decade = query.matches_decade(s);
            let tag = query.matches_tag(s);
            let stars = query.matches_stars(s);
            let source = query.matches_source(s);

            if genre && decade && tag && stars && source {
                f.language_total += 1;
                f.languages.count(s.language.as_deref(), LANGUAGE_SEPARATORS);
            }

            if language && decade && tag && stars && source {
                f.genre_total += 1;
                f.genres.count(s.genre.as_deref(), GENRE_SEPARATORS);
            }

            if language && genre && decade && stars && source {
                f.tag_total += 1;
                f.tags.count(s.tags.as_deref(), TAG_SEPARATORS);
            }

            if language && genre && decade && tag && source {
                f.stars_total += 1;
                if let Some(n) = s.stars() {
                    *f.stars.entry(n).or_default() += 1;
                }

                f.favourites += usize::from(query.favourite_ids.contains(&s.id));
                f.broken += usize::from(query.broken_ids.contains(&s.id));
                f.blacklisted += usize::from(query.blacklisted_ids.contains(&s.id));
                f.duets += usize::from(s.is_duet);
            }

            if language && genre && tag && stars && source {
                f.decade_total += 1;
                if let Some(decade) = s.decade() {
                    *f.decades.entry(decade).or_default() += 1;
                }
            }

            if language && genre && decade && tag && stars {
                f.sources_total += 1;
                match f.sources.get_mut(&s.source_id) {
                    Some(n) => *n += 1,
                    None => {
                        f.sources.insert(s.source_id.clone(), 1);
                    }
                }
            }
        }

        f
    }
}

/// Songs per text, ignoring case; the first spelling is kept. In JSON an object: `{"English": 2}`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CountsByText {
    entries: Vec<(String, usize)>,
    index_by_key: HashMap<String, usize>,
}

impl CountsByText {
    pub fn get(&self, text: &str) -> Option<usize> {
        self.index_by_key.get(&case_key(text)).map(|&i| self.entries[i].1)
    }

    /// In the order the texts were first seen.
    pub fn iter(&self) -> impl Iterator<Item = (&str, usize)> {
        self.entries.iter().map(|(text, n)| (text.as_str(), *n))
    }

    /// The texts most songs have first, those of as many songs by name.
    pub fn most_first(&self) -> Vec<String> {
        let mut entries: Vec<&(String, usize)> = self.entries.iter().collect();
        entries.sort_by(|(a, of_a), (b, of_b)| of_b.cmp(of_a).then_with(|| cmp_ignore_case(a, b)));
        entries.into_iter().map(|(text, _)| text.clone()).collect()
    }

    /// Counts a song for every entry of its list. "English, english" counts once for English.
    fn count(&mut self, list: Option<&str>, separators: &[char]) {
        let mut seen = Vec::new();
        for text in value_list::split(list, separators) {
            let key = case_key(text);
            if seen.contains(&key) {
                continue;
            }

            match self.index_by_key.get(&key) {
                Some(&i) => self.entries[i].1 += 1,
                None => {
                    self.index_by_key.insert(key.clone(), self.entries.len());
                    self.entries.push((text.to_owned(), 1));
                }
            }
            seen.push(key);
        }
    }
}

impl Serialize for CountsByText {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.iter())
    }
}
