//! One rule for the six media cases on every display, so the Game Player box always shows what the beamers show behind
//! the game. Video cases (2, 3, 4, 6) differ from image cases (1, 5) only while the song runs.

use serde::{Deserialize, Serialize};

use super::PlaybackState;

/// What fills the background of a beamer / the Game Player box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StageLayer {
    /// Nothing song-related (beamer start view, empty player).
    None,
    /// Song picture ([`SongPicture::candidates`](crate::songs::SongPicture::candidates)), blurred.
    BlurredPicture,
    /// Song picture, sharp.
    Picture,
    /// Song backdrop ([`SongPicture::backdrop_candidates`](crate::songs::SongPicture::backdrop_candidates)), sharp and
    /// dimmed — songs without video.
    Backdrop,
    /// The video; the song picture lies under it until its first frame.
    Video,
}

impl StageLayer {
    pub fn on_beamer(state: PlaybackState, has_video: bool) -> Self {
        match state {
            PlaybackState::Idle | PlaybackState::Loaded => Self::None,
            PlaybackState::Preview | PlaybackState::Score => Self::BlurredPicture,
            // The media only starts at "go": until then the picture, then the video takes over.
            PlaybackState::Countdown => Self::Picture,
            PlaybackState::Playing | PlaybackState::Paused => Self::while_running(has_video),
        }
    }

    /// The DJ's small monitor: the song picture whenever a song is loaded, the stage while it runs.
    pub fn in_game_player_box(state: PlaybackState, has_video: bool) -> Self {
        match state {
            PlaybackState::Idle => Self::None,
            PlaybackState::Playing | PlaybackState::Paused => Self::while_running(has_video),
            _ => Self::Picture,
        }
    }

    fn while_running(has_video: bool) -> Self {
        if has_video { Self::Video } else { Self::Backdrop }
    }
}
