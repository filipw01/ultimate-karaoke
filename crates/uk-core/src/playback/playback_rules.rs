//! Which Game Player transport action is allowed in which state. Four buttons: Home (beamers to the start view, song
//! stays loaded), Get ready, Play/Pause, Stop (score screen).

use serde::{Deserialize, Serialize};

use super::PlaybackState;

/// What the combined play/pause button does in a state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayButton {
    Play,
    Pause,
    Resume,
}

impl PlaybackState {
    pub fn can_play_background_music(self) -> bool {
        matches!(self, Self::Idle | Self::Loaded | Self::Score)
    }

    /// Back to the beamers' start view. Never while a song runs — that is Stop's job.
    pub fn can_home(self) -> bool {
        matches!(self, Self::Preview | Self::Score)
    }

    pub fn can_get_ready(self, any_display_open: bool) -> bool {
        any_display_open && matches!(self, Self::Loaded | Self::Score)
    }

    /// Starts the countdown; from the score screen it replays the same song from the beginning.
    pub fn can_play(self, any_display_open: bool) -> bool {
        any_display_open && matches!(self, Self::Loaded | Self::Preview | Self::Score)
    }

    pub fn can_pause(self) -> bool {
        self == Self::Playing
    }

    pub fn can_resume(self) -> bool {
        self == Self::Paused
    }

    pub fn can_stop(self) -> bool {
        matches!(self, Self::Countdown | Self::Playing | Self::Paused)
    }

    /// The DJ mic is heard only while no song runs (from the countdown on, the singers' mics have the speaker).
    pub fn dj_mic_allowed(self) -> bool {
        !self.can_stop()
    }

    /// Pause only once the song plays — during the countdown the button still shows play (disabled).
    pub fn play_button(self) -> PlayButton {
        match self {
            Self::Playing => PlayButton::Pause,
            Self::Paused => PlayButton::Resume,
            _ => PlayButton::Play,
        }
    }

    pub fn play_button_enabled(self, any_display_open: bool) -> bool {
        match self.play_button() {
            PlayButton::Pause => self.can_pause(),
            PlayButton::Resume => self.can_resume(),
            PlayButton::Play => self.can_play(any_display_open),
        }
    }
}
