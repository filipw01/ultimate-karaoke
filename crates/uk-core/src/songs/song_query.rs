use std::cmp::Ordering;
use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::value_list::{self, GENRE_SEPARATORS, LANGUAGE_SEPARATORS, TAG_SEPARATORS};
use super::{Song, SongSearch};
use crate::casing::cmp_ignore_case;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SongSort {
    #[default]
    Artist,
    Title,
    Year,
    Language,
    Source,
    /// By USDB views; local songs (no views) count as lowest.
    Rating,
    Genre,
    Edition,
    Creator,
    Bpm,
    Tags,
}

/// A set of song ids ([`Song::id`]), shared without copying.
pub type SongIds = Arc<HashSet<String>>;

/// Library search, filters and sort. Text comparisons ignore case. Ties break by artist (or by title when sorting by
/// artist), always ascending.
///
/// The interface sends the choices; the sets of marked songs are the backend's and are not part of the JSON.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SongQuery {
    /// Words to find in title or artist ([`SongSearch`]: accents, punctuation and order ignored); empty matches
    /// everything. Fewer than [`SIMILAR_BELOW`](Self::SIMILAR_BELOW) songs found → songs with a typo's distance are
    /// added.
    pub search: String,
    /// `None` = any language. One entry of the song's list ("French" finds "English, French").
    pub language: Option<String>,
    /// `None` = any genre. One entry of the song's list, like `language`.
    pub genre: Option<String>,
    /// `None` = any tag. One entry of the song's tags; [`Song::DRAFT_TAG`] finds the drafts.
    pub tag: Option<String>,
    /// Song sources to keep ([`Song::source_id`]); `None` = all sources.
    pub source_ids: Option<HashSet<String>>,
    /// Exact [`Song::stars`]; songs without stars (local) are dropped. `None` = no rating filter.
    pub stars: Option<i32>,
    /// The rating filter's "Favourites": only songs in `favourite_ids`.
    pub favourites_only: bool,
    /// The rating filter's "Duets": only songs with two voices.
    pub duets_only: bool,
    /// The rating filter's "Broken" (shown while broken songs are): only songs in `broken_ids`.
    pub broken_only: bool,
    /// The rating filter's "Blacklisted" (shown while blacklisted songs are): only songs in `blacklisted_ids`.
    pub blacklisted_only: bool,
    pub sort_by: SongSort,
    pub descending: bool,

    /// The DJ's favourites — filtered on with `favourites_only`, counted in the facets.
    #[serde(skip)]
    pub favourite_ids: SongIds,
    /// Songs the DJ marked broken — filtered on with `broken_only`, counted in the facets.
    #[serde(skip)]
    pub broken_ids: SongIds,
    /// Songs the DJ blacklisted — filtered on with `blacklisted_only`, counted in the facets.
    #[serde(skip)]
    pub blacklisted_ids: SongIds,
    /// Songs left out everywhere, filters and counts included (broken or blacklisted songs while they are not shown).
    #[serde(skip)]
    pub hidden: SongIds,
}

impl SongQuery {
    /// Below this many plain matches, the search also lists songs that match with a typo or two.
    pub const SIMILAR_BELOW: usize = 10;

    // One predicate per filter, so `SongFacets` can count each filter's entries under all the others.

    pub fn matches_language(&self, song: &Song) -> bool {
        matches_entry(&self.language, &song.language, LANGUAGE_SEPARATORS)
    }

    pub fn matches_genre(&self, song: &Song) -> bool {
        matches_entry(&self.genre, &song.genre, GENRE_SEPARATORS)
    }

    pub fn matches_tag(&self, song: &Song) -> bool {
        matches_entry(&self.tag, &song.tags, TAG_SEPARATORS)
    }

    pub fn matches_stars(&self, song: &Song) -> bool {
        if self.favourites_only {
            self.favourite_ids.contains(&song.id)
        } else if self.broken_only {
            self.broken_ids.contains(&song.id)
        } else if self.blacklisted_only {
            self.blacklisted_ids.contains(&song.id)
        } else if self.duets_only {
            song.is_duet
        } else {
            self.stars.is_none() || song.stars() == self.stars
        }
    }

    pub fn matches_source(&self, song: &Song) -> bool {
        self.source_ids.as_ref().is_none_or(|ids| ids.contains(&song.source_id))
    }

    pub fn is_hidden(&self, song: &Song) -> bool {
        self.hidden.contains(&song.id)
    }

    /// The songs to list, in order. `source_label` is the display name of a source id; sorting by source orders by
    /// this, not by the id.
    pub fn apply<'a>(&self, songs: &'a [Song], source_label: impl Fn(&str) -> String) -> Vec<&'a Song> {
        let search = SongSearch::new(&self.search);
        let filters = |s: &Song| {
            !self.is_hidden(s)
                && self.matches_language(s)
                && self.matches_genre(s)
                && self.matches_tag(s)
                && self.matches_stars(s)
                && self.matches_source(s)
        };
        let mut found: Vec<&Song> = songs.iter().filter(|s| filters(s) && search.matches(s)).collect();
        // Few songs found: a typo is likely — songs that match with one are added (never when the search found plenty).
        if !search.is_empty() && found.len() < Self::SIMILAR_BELOW {
            found.extend(songs.iter().filter(|s| filters(s) && !search.matches(s) && search.matches_similar(s)));
        }

        match self.sort_by {
            SongSort::Artist => self.sort(&mut found, |a, b| cmp_ignore_case(&a.artist, &b.artist)),
            SongSort::Title => self.sort(&mut found, |a, b| cmp_ignore_case(&a.title, &b.title)),
            SongSort::Year => self.sort(&mut found, |a, b| a.year.unwrap_or(0).cmp(&b.year.unwrap_or(0))),
            SongSort::Language => self.sort(&mut found, |a, b| cmp_optional(&a.language, &b.language)),
            SongSort::Source => {
                self.sort(&mut found, |a, b| cmp_ignore_case(&source_label(&a.source_id), &source_label(&b.source_id)));
            }
            SongSort::Rating => self.sort(&mut found, |a, b| a.usdb_views.unwrap_or(-1).cmp(&b.usdb_views.unwrap_or(-1))),
            SongSort::Genre => self.sort(&mut found, |a, b| cmp_optional(&a.genre, &b.genre)),
            SongSort::Edition => self.sort(&mut found, |a, b| cmp_optional(&a.edition, &b.edition)),
            SongSort::Creator => self.sort(&mut found, |a, b| cmp_optional(&a.creator, &b.creator)),
            SongSort::Bpm => self.sort(&mut found, |a, b| a.bpm.total_cmp(&b.bpm)),
            SongSort::Tags => self.sort(&mut found, |a, b| cmp_optional(&a.tags, &b.tags)),
        }

        found
    }

    /// By `key`, then artist, then title. Only the key follows `descending`.
    fn sort(&self, songs: &mut [&Song], key: impl Fn(&Song, &Song) -> Ordering) {
        songs.sort_by(|a, b| {
            let by_key = if self.descending { key(b, a) } else { key(a, b) };
            by_key.then_with(|| cmp_ignore_case(&a.artist, &b.artist)).then_with(|| cmp_ignore_case(&a.title, &b.title))
        });
    }
}

fn matches_entry(chosen: &Option<String>, list: &Option<String>, separators: &[char]) -> bool {
    chosen.as_ref().is_none_or(|c| value_list::contains(list.as_deref(), c, separators))
}

fn cmp_optional(a: &Option<String>, b: &Option<String>) -> Ordering {
    cmp_ignore_case(a.as_deref().unwrap_or_default(), b.as_deref().unwrap_or_default())
}
