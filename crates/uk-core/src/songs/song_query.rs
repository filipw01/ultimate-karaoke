use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::value_list::{self, GENRE_SEPARATORS, LANGUAGE_SEPARATORS, TAG_SEPARATORS};
use super::{Hit, RatingSummaries, RatingSummary, SearchScope, Song, SongSearch};
use crate::casing::cmp_ignore_case;
use crate::history::PlayCounts;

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
    /// By [`SongQuery::play_counts`]; songs never played count as 0.
    Plays,
    /// By how many phones rated the song ([`SongQuery::ratings`]). Not `Rating`, which is USDB's.
    Ratings,
    /// By the guests' average "how did you like it?".
    Liked,
    /// By the guests' average "how well did lyrics and notes match the music?".
    Accuracy,
}

impl SongSort {
    fn is_by_guests(self) -> bool {
        matches!(self, Self::Ratings | Self::Liked | Self::Accuracy)
    }
}

/// A set of song ids ([`Song::id`]), shared without copying.
pub type SongIds = Arc<HashSet<String>>;

/// Library search, filters and sort. Text comparisons ignore case. Ties break by artist (or by title when sorting by
/// artist), always ascending. With a search the best [`Hit`]s come first; the sort orders the songs of the same hit.
///
/// The interface sends the choices; the sets of marked songs are the backend's and are not part of the JSON.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SongQuery {
    /// Words to find in title or artist ([`SongSearch`]: accents, punctuation and order ignored); empty matches
    /// everything. Fewer than [`SIMILAR_BELOW`](Self::SIMILAR_BELOW) songs found → songs with a typo's distance are
    /// added.
    pub search: String,
    /// Where `search` looks: title or artist, only the artist, or only the title.
    pub search_in: SearchScope,
    /// `None` = any language. One entry of the song's list ("French" finds "English, French").
    pub language: Option<String>,
    /// `None` = any genre. One entry of the song's list, like `language`.
    pub genre: Option<String>,
    /// `None` = any year. Else [`Song::decade`]; songs without a year are dropped.
    pub decade: Option<i32>,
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

    /// The host's favourites — filtered on with `favourites_only`, counted in the facets.
    #[serde(skip)]
    pub favourite_ids: SongIds,
    /// Songs the host marked broken — filtered on with `broken_only`, counted in the facets.
    #[serde(skip)]
    pub broken_ids: SongIds,
    /// Songs the host blacklisted — filtered on with `blacklisted_only`, counted in the facets.
    #[serde(skip)]
    pub blacklisted_ids: SongIds,
    /// Songs left out everywhere, filters and counts included (broken or blacklisted songs while they are not shown).
    #[serde(skip)]
    pub hidden: SongIds,
    /// What [`SongSort::Plays`] orders by: [`play_counts`](crate::history::play_counts).
    #[serde(skip)]
    pub play_counts: PlayCounts,
    /// For the sorts by guests' ratings: [`SongRatings::summaries`](super::SongRatings::summaries).
    #[serde(skip)]
    pub ratings: RatingSummaries,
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

    pub fn matches_decade(&self, song: &Song) -> bool {
        self.decade.is_none() || song.decade() == self.decade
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
    /// this, not by the id. For one query after another over the same songs, [`SongOrder::apply`] is faster.
    pub fn apply<'a>(&self, songs: &'a [Song], source_label: impl Fn(&str) -> String) -> Vec<&'a Song> {
        let hits = self.find(songs);
        let mut sorted: Vec<&Song> = songs.iter().zip(&hits).filter(|(_, hit)| hit.is_some()).map(|(s, _)| s).collect();
        self.sort(&mut sorted, source_label);
        best_first(sorted.into_iter().filter_map(|song| Some((hits[songs.element_offset(song)?]?, song))).collect())
    }

    /// For each song how well it fits the search; `None`: it is not listed.
    fn find(&self, songs: &[Song]) -> Vec<Option<Hit>> {
        let search = SongSearch::new(&self.search).only_in(self.search_in);
        let filters = |s: &Song| {
            !self.is_hidden(s)
                && self.matches_language(s)
                && self.matches_genre(s)
                && self.matches_decade(s)
                && self.matches_tag(s)
                && self.matches_stars(s)
                && self.matches_source(s)
        };
        let found: Vec<Option<Hit>> = songs.iter().map(|s| if filters(s) { search.hit(s) } else { None }).collect();
        // Few songs found: a typo is likely — songs that match with one are added (never when the search found plenty).
        if search.is_empty() || found.iter().flatten().count() >= Self::SIMILAR_BELOW {
            return found;
        }

        let similar = |s: &Song| (filters(s) && search.matches_similar(s)).then_some(Hit::Similar);
        songs.iter().zip(found).map(|(s, found)| found.or_else(|| similar(s))).collect()
    }

    fn sort(&self, songs: &mut [&Song], source_label: impl Fn(&str) -> String) {
        match self.sort_by {
            SongSort::Artist => self.sort_by_key(songs, |a, b| cmp_ignore_case(&a.artist, &b.artist)),
            SongSort::Title => self.sort_by_key(songs, |a, b| cmp_ignore_case(&a.title, &b.title)),
            SongSort::Year => self.sort_by_key(songs, |a, b| a.year.unwrap_or(0).cmp(&b.year.unwrap_or(0))),
            SongSort::Language => self.sort_by_key(songs, |a, b| cmp_optional(&a.language, &b.language)),
            SongSort::Source => {
                self.sort_by_key(songs, |a, b| cmp_ignore_case(&source_label(&a.source_id), &source_label(&b.source_id)));
            }
            SongSort::Rating => {
                self.sort_by_key(songs, |a, b| a.usdb_views.unwrap_or(-1).cmp(&b.usdb_views.unwrap_or(-1)));
            }
            SongSort::Genre => self.sort_by_key(songs, |a, b| cmp_optional(&a.genre, &b.genre)),
            SongSort::Edition => self.sort_by_key(songs, |a, b| cmp_optional(&a.edition, &b.edition)),
            SongSort::Creator => self.sort_by_key(songs, |a, b| cmp_optional(&a.creator, &b.creator)),
            SongSort::Bpm => self.sort_by_key(songs, |a, b| a.bpm.total_cmp(&b.bpm)),
            SongSort::Tags => self.sort_by_key(songs, |a, b| cmp_optional(&a.tags, &b.tags)),
            SongSort::Plays => {
                let plays = |s: &Song| self.play_counts.get(&s.id).copied().unwrap_or(0);
                self.sort_by_key(songs, |a, b| plays(a).cmp(&plays(b)));
            }
            SongSort::Ratings => self.sort_by_rating(songs, |r| Some(r.count as f64)),
            SongSort::Liked => self.sort_by_rating(songs, |r| r.liked),
            SongSort::Accuracy => self.sort_by_rating(songs, |r| r.accuracy),
        }
    }

    /// Songs without a value come last in both directions: lowest first is for finding the bad songs, not the thousands
    /// nobody rated. Equal values: more ratings first (the surer average).
    fn sort_by_rating(&self, songs: &mut [&Song], value: impl Fn(&RatingSummary) -> Option<f64>) {
        let rating_of = |s: &Song| self.ratings.get(&s.id);
        songs.sort_by(|a, b| {
            let (of_a, of_b) = (rating_of(a), rating_of(b));
            let by_value = match (of_a.and_then(&value), of_b.and_then(&value)) {
                (Some(a), Some(b)) if self.descending => b.total_cmp(&a),
                (Some(a), Some(b)) => a.total_cmp(&b),
                (a, b) => a.is_none().cmp(&b.is_none()),
            };
            let count = |r: Option<&RatingSummary>| r.map_or(0, |r| r.count);
            by_value.then_with(|| count(of_b).cmp(&count(of_a))).then_with(|| cmp_names(a, b))
        });
    }

    /// By `key`, then artist, then title. Only the key follows `descending`.
    fn sort_by_key(&self, songs: &mut [&Song], key: impl Fn(&Song, &Song) -> Ordering) {
        songs.sort_by(|a, b| {
            let by_key = if self.descending { key(b, a) } else { key(a, b) };
            by_key.then_with(|| cmp_names(a, b))
        });
    }
}

/// All songs in the order of the last query, so the next one only has to filter: with the 30,000 songs of USDB, sorting
/// them again at every key press would be felt. The answers are those of [`SongQuery::apply`].
#[derive(Debug, Clone, Default)]
pub struct SongOrder {
    songs: Arc<Vec<Song>>,
    sort_by: SongSort,
    descending: bool,
    /// The sources' names, when the order follows them.
    source_labels: BTreeMap<String, String>,
    /// The numbers, when the order follows them.
    play_counts: PlayCounts,
    ratings: RatingSummaries,
    /// Positions in `songs`.
    order: Vec<usize>,
}

impl SongOrder {
    /// The songs to list, in order. Sorts only when there are other songs, another sort, or other names of sources, play
    /// counts or ratings while sorting by them.
    pub fn apply<'a>(
        &mut self,
        query: &SongQuery,
        songs: &'a Arc<Vec<Song>>,
        source_label: impl Fn(&str) -> String,
    ) -> Vec<&'a Song> {
        let source_labels = if query.sort_by == SongSort::Source { labels(songs, source_label) } else { BTreeMap::new() };
        let play_counts = if query.sort_by == SongSort::Plays { query.play_counts.clone() } else { PlayCounts::default() };
        let ratings = if query.sort_by.is_by_guests() { query.ratings.clone() } else { RatingSummaries::default() };
        let is_sorted = Arc::ptr_eq(songs, &self.songs)
            && (query.sort_by, query.descending) == (self.sort_by, self.descending)
            && source_labels == self.source_labels
            && (Arc::ptr_eq(&play_counts, &self.play_counts) || play_counts == self.play_counts)
            && (Arc::ptr_eq(&ratings, &self.ratings) || ratings == self.ratings);
        if !is_sorted {
            let mut sorted: Vec<&Song> = songs.iter().collect();
            query.sort(&mut sorted, |id| source_labels.get(id).cloned().unwrap_or_default());
            let order = sorted.into_iter().filter_map(|song| songs.element_offset(song)).collect();
            let SongQuery { sort_by, descending, .. } = *query;
            *self = Self { songs: songs.clone(), sort_by, descending, source_labels, play_counts, ratings, order };
        }

        // Searched in the order of the library: hopping through the memory in the order of the list takes twice as long.
        let found = query.find(songs);
        best_first(self.order.iter().filter_map(|&i| Some((found[i]?, &songs[i]))).collect())
    }
}

/// Songs of the same hit stay in their order.
fn best_first(mut found: Vec<(Hit, &Song)>) -> Vec<&Song> {
    found.sort_by_key(|(hit, _)| *hit);
    found.into_iter().map(|(_, song)| song).collect()
}

fn labels(songs: &[Song], source_label: impl Fn(&str) -> String) -> BTreeMap<String, String> {
    let mut labels = BTreeMap::new();
    for song in songs {
        if !labels.contains_key(&song.source_id) {
            labels.insert(song.source_id.clone(), source_label(&song.source_id));
        }
    }

    labels
}

fn matches_entry(chosen: &Option<String>, list: &Option<String>, separators: &[char]) -> bool {
    chosen.as_ref().is_none_or(|c| value_list::contains(list.as_deref(), c, separators))
}

fn cmp_names(a: &Song, b: &Song) -> Ordering {
    cmp_ignore_case(&a.artist, &b.artist).then_with(|| cmp_ignore_case(&a.title, &b.title))
}

fn cmp_optional(a: &Option<String>, b: &Option<String>) -> Ordering {
    cmp_ignore_case(a.as_deref().unwrap_or_default(), b.as_deref().unwrap_or_default())
}
