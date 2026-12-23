use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{Song, SongKey, StoreError, UsdbCatalogEntry, song_key, source_of};

pub const MIN_STARS: i32 = 1;
pub const MAX_STARS: i32 = 5;

/// One phone's rating of a song it saw sung: how the guest liked it, and how well its lyrics and notes matched the music,
/// so the host can spot bad files. Either may be missing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongRating {
    pub song_id: String,
    /// The phone's random songbook id.
    pub client_id: String,
    /// [`MIN_STARS`] to [`MAX_STARS`].
    pub liked: Option<i32>,
    /// As `liked`.
    pub accuracy: Option<i32>,
    /// When the phone last rated the song.
    pub at_utc: DateTime<Utc>,
    /// Kept with the title so a local song's ratings find it again after its folder moved (its id contains its path).
    pub artist: String,
    pub title: String,
}

impl SongRating {
    /// What a phone may send: each part 1–5 or left out, at least one given.
    pub fn is_valid(liked: Option<i32>, accuracy: Option<i32>) -> bool {
        let given = [liked, accuracy];
        given.iter().any(Option::is_some) && given.iter().flatten().all(|stars| (MIN_STARS..=MAX_STARS).contains(stars))
    }
}

/// What all phones together think of a song.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RatingSummary {
    /// How many phones rated it.
    pub count: usize,
    /// Average stars of those that gave them.
    pub liked: Option<f64>,
    /// As `liked`.
    pub accuracy: Option<f64>,
}

impl RatingSummary {
    fn of<'a>(ratings: impl Iterator<Item = &'a SongRating> + Clone) -> Self {
        fn average(stars: impl Iterator<Item = i32>) -> Option<f64> {
            let (sum, count) = stars.fold((0, 0), |(sum, count), stars| (sum + stars, count + 1));
            (count > 0).then(|| f64::from(sum) / f64::from(count))
        }

        Self {
            count: ratings.clone().count(),
            liked: average(ratings.clone().filter_map(|r| r.liked)),
            accuracy: average(ratings.filter_map(|r| r.accuracy)),
        }
    }
}

/// By song id, shared without copying. Unrated songs are absent.
pub type RatingSummaries = Arc<HashMap<String, RatingSummary>>;

/// All guests' ratings. One per phone and song: rating again replaces the parts given again.
#[derive(Debug, Clone, Default)]
pub struct SongRatings {
    /// Song id → phone id → its rating.
    by_song: BTreeMap<String, BTreeMap<String, SongRating>>,
    summaries: RatingSummaries,
}

/// A song whose ratings have another id now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatingsMove {
    pub from_song_id: String,
    pub to_song_id: String,
}

impl SongRatings {
    pub fn new(ratings: impl IntoIterator<Item = SongRating>) -> Self {
        let mut all = Self::default();
        for rating in ratings {
            all.put(rating);
        }

        let summaries = all.by_song.iter().map(|(id, phones)| (id.clone(), RatingSummary::of(phones.values())));
        all.summaries = Arc::new(summaries.collect());
        all
    }

    pub fn summaries(&self) -> &RatingSummaries {
        &self.summaries
    }

    pub fn summary_of(&self, song_id: &str) -> Option<RatingSummary> {
        self.summaries.get(song_id).copied()
    }

    /// This phone's rating of the song.
    pub fn of(&self, song_id: &str, client_id: &str) -> Option<&SongRating> {
        self.by_song.get(song_id)?.get(client_id)
    }

    /// The phone rates the song: a part given replaces its earlier value, a part left out keeps it. Check the stars first
    /// ([`SongRating::is_valid`]). Returns the rating as it now stands, to be stored.
    pub fn rate(
        &mut self,
        song: &Song,
        client_id: &str,
        liked: Option<i32>,
        accuracy: Option<i32>,
        at_utc: DateTime<Utc>,
    ) -> SongRating {
        let earlier = self.of(&song.id, client_id);
        let rating = SongRating {
            song_id: song.id.clone(),
            client_id: client_id.to_owned(),
            liked: liked.or(earlier.and_then(|r| r.liked)),
            accuracy: accuracy.or(earlier.and_then(|r| r.accuracy)),
            at_utc,
            artist: song.artist.clone(),
            title: song.title.clone(),
        };
        self.put(rating.clone());
        self.summarise(&song.id);
        rating
    }

    /// Ratings of a local song that is gone move to a song of the same source with the same artist and title that has
    /// none yet: the rule of [`SongMarks::reattach`](super::SongMarks::reattach). Returns the moves, for the store.
    pub fn reattach(&mut self, library: &[Song]) -> Vec<RatingsMove> {
        let present: HashSet<&str> = library.iter().map(|s| s.id.as_str()).collect();
        let is_gone = |id: &&String| !present.contains(id.as_str()) && source_of(id) != UsdbCatalogEntry::SOURCE_ID;
        let gone: Vec<String> = self.by_song.keys().filter(is_gone).cloned().collect();
        if gone.is_empty() {
            return Vec::new();
        }

        let mut unrated: HashMap<SongKey, Vec<&Song>> = HashMap::new();
        // In reverse, so `pop` gives the songs in library order.
        for s in library.iter().rev().filter(|s| s.usdb_id.is_none() && !self.by_song.contains_key(&s.id)) {
            unrated.entry(song_key(&s.source_id, &s.artist, &s.title)).or_default().push(s);
        }

        let mut moves = Vec::new();
        for from in gone {
            let Some(any) = self.by_song[&from].values().next() else { continue };
            let key = song_key(source_of(&from), &any.artist, &any.title);
            let Some(song) = unrated.get_mut(&key).and_then(Vec::pop) else { continue };
            for rating in self.by_song.remove(&from).into_iter().flat_map(BTreeMap::into_values) {
                self.put(SongRating { song_id: song.id.clone(), ..rating });
            }

            Arc::make_mut(&mut self.summaries).remove(&from);
            self.summarise(&song.id);
            moves.push(RatingsMove { from_song_id: from, to_song_id: song.id.clone() });
        }

        moves
    }

    fn put(&mut self, rating: SongRating) {
        self.by_song.entry(rating.song_id.clone()).or_default().insert(rating.client_id.clone(), rating);
    }

    fn summarise(&mut self, song_id: &str) {
        if let Some(phones) = self.by_song.get(song_id) {
            Arc::make_mut(&mut self.summaries).insert(song_id.to_owned(), RatingSummary::of(phones.values()));
        }
    }
}

/// Persists guests' ratings (in the library database, so they survive restarts and rescans).
pub trait SongRatingStore: Send + Sync {
    fn all(&self) -> Result<Vec<SongRating>, StoreError>;
    /// Replaces the phone's earlier rating of the song.
    fn save(&self, rating: &SongRating) -> Result<(), StoreError>;
    /// The song's ratings belong to its new id, which has none yet.
    fn move_song(&self, from_song_id: &str, to_song_id: &str) -> Result<(), StoreError>;
}
