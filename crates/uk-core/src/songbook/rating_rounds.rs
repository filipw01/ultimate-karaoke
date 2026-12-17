use crate::playback::PlaybackState;
use crate::songs::Song;

/// The song guests may rate on their phones right now.
#[derive(Debug, Clone, PartialEq)]
pub struct RatingRound {
    /// New every time a song was sung through: a phone that closed the rating card sees it again after the next
    /// performance, even of the same song.
    pub id: String,
    pub song: Song,
}

/// When phones may rate: from a song sung through (its score screen) until the next song starts (its countdown). Loading
/// the next song or its "Get ready" screen leaves the round open: guests rate while the next singers get ready. A song
/// broken off in the middle opens none.
#[derive(Debug, Default)]
pub struct RatingRounds {
    open: Option<RatingRound>,
}

impl RatingRounds {
    pub fn open(&self) -> Option<&RatingRound> {
        self.open.as_ref()
    }

    /// Call on every change of the playback state. Returns whether [`open`](Self::open) changed.
    ///
    /// - `sung_through`: for `Score`, what [`sung_through`](crate::playback::sung_through) says.
    /// - `song`: the one on stage.
    /// - `new_id`: a new unique id.
    pub fn follow(
        &mut self,
        state: PlaybackState,
        sung_through: bool,
        song: Option<&Song>,
        new_id: impl FnOnce() -> String,
    ) -> bool {
        if state == PlaybackState::Score
            && sung_through
            && let Some(song) = song
        {
            self.open = Some(RatingRound { id: new_id(), song: song.clone() });
            return true;
        }

        state.can_stop() && self.open.take().is_some()
    }

    /// Phones may rate only the song of the open round.
    pub fn accepts(&self, song_id: &str) -> bool {
        self.open.as_ref().is_some_and(|round| round.song.id == song_id)
    }
}
