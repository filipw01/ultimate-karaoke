//! Guests' ratings from their phones, and the song they may rate right now. Ported from Ultrastar DJ's
//! `SongRatingsService.cs`; the rules are `uk-core`'s.

use std::hash::{BuildHasher, RandomState};
use std::sync::Mutex;

use chrono::Utc;
use uk_core::playback::PlaybackState;
use uk_core::songbook::{RatingRound, RatingRounds};
use uk_core::songs::{RatingSummaries, RatingSummary, Song, SongRating, SongRatingStore, SongRatings, StoreError};

use crate::lock;

pub struct Ratings {
    store: Box<dyn SongRatingStore>,
    state: Mutex<State>,
}

struct State {
    ratings: SongRatings,
    rounds: RatingRounds,
}

impl Ratings {
    pub fn open(store: impl SongRatingStore + 'static) -> Result<Self, StoreError> {
        let state = State { ratings: SongRatings::new(store.all()?), rounds: RatingRounds::default() };
        Ok(Self { store: Box::new(store), state: Mutex::new(state) })
    }

    /// A song is on its score screen ([`Event::Sung`](crate::Event::Sung)): if it was sung through, phones may rate it.
    pub fn song_sung(&self, song: &Song, finished: bool) {
        lock(&self.state).rounds.follow(PlaybackState::Score, finished, Some(song), new_id);
    }

    /// On every change of the stage: the round ends when the next song starts.
    pub fn stage_changed(&self, state: PlaybackState) {
        // The score screen is `song_sung`'s.
        if state != PlaybackState::Score {
            lock(&self.state).rounds.follow(state, false, None, new_id);
        }
    }

    /// The evening is over, by hand or by itself: no phone asks about its last song any more. The stars given stay.
    pub fn evening_ended(&self) {
        lock(&self.state).rounds = RatingRounds::default();
    }

    /// What phones may rate now.
    pub fn round(&self) -> Option<RatingRound> {
        lock(&self.state).rounds.open().cloned()
    }

    /// For the library's columns and its sorting.
    pub fn summaries(&self) -> RatingSummaries {
        lock(&self.state).ratings.summaries().clone()
    }

    pub fn summary_of(&self, song_id: &str) -> Option<RatingSummary> {
        lock(&self.state).ratings.summary_of(song_id)
    }

    /// This phone's rating of the song.
    pub fn of(&self, song_id: &str, client_id: &str) -> Option<SongRating> {
        lock(&self.state).ratings.of(song_id, client_id).cloned()
    }

    /// A phone rates the song of the open round; a part left out keeps its earlier stars. The stars have been checked
    /// ([`SongRating::is_valid`]). False: another song has started.
    pub fn rate(&self, song_id: &str, client_id: &str, liked: Option<i32>, accuracy: Option<i32>) -> bool {
        let State { ratings, rounds } = &mut *lock(&self.state);
        let Some(round) = rounds.open().filter(|_| rounds.accepts(song_id)) else { return false };
        let rating = ratings.rate(&round.song, client_id, liked, accuracy, Utc::now());
        // It counts until the app closes
        if let Err(e) = self.store.save(&rating) {
            log::error!("A rating of {song_id} could not be saved: {e}");
        }
        true
    }

    /// Ratings follow local songs whose folder moved. True: the numbers in the library are others now.
    pub fn library_changed(&self, songs: &[Song]) -> bool {
        let moves = lock(&self.state).ratings.reattach(songs);
        for moved in &moves {
            if let Err(e) = self.store.move_song(&moved.from_song_id, &moved.to_song_id) {
                log::error!("The ratings of {} could not be moved: {e}", moved.from_song_id);
            }
        }
        !moves.is_empty()
    }
}

/// Only to tell one round from the next, also after a restart.
fn new_id() -> String {
    format!("{:016x}", RandomState::new().hash_one(Utc::now()))
}
