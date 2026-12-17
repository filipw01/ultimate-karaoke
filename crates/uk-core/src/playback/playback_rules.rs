//! Which Game Player transport action is allowed in which state. Four buttons: Home (beamers to the start view, song
//! stays loaded), Get ready, Play/Pause, Stop (score screen).

use chrono::TimeDelta;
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

    /// Skipping ahead: while the song plays or is paused — during the countdown nothing plays yet.
    pub fn can_skip(self) -> bool {
        matches!(self, Self::Playing | Self::Paused)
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

/// A jump shorter than this is a slip on the progress line, not a skip.
pub const MIN_SKIP_SEC: f64 = 1.0;

/// Where a skip from `position_sec` towards `requested_sec` lands (game time): forward only — going back would let the
/// singers score notes again — and at most to `end_sec`, where the song finishes as if played through. `None` when that is
/// not at least [`MIN_SKIP_SEC`] ahead.
pub fn skip_target(position_sec: f64, requested_sec: f64, end_sec: f64) -> Option<f64> {
    if requested_sec.is_nan() {
        return None;
    }

    let target = requested_sec.min(end_sec);
    (target - position_sec >= MIN_SKIP_SEC).then_some(target)
}

/// A song that stops was sung through, not broken off: it reached its end — the end of its audio (the song's end, or the
/// media's) or the end of its last note, whichever comes first. Never when stopped before it started (countdown), and never
/// when the DJ jumped over notes to get there (skipping an intro or a break is fine).
///
/// - `before`: the state the song was stopped in.
/// - `reached_end`: it stopped by itself at the song's or the media's end.
/// - `position_sec`, `last_note_end_sec`: game time at the stop, and where the last note ends.
/// - `skipped_notes`: [`GameSession::skipped_notes`](crate::game::GameSession::skipped_notes).
pub fn sung_through(
    before: PlaybackState,
    reached_end: bool,
    position_sec: f64,
    last_note_end_sec: f64,
    skipped_notes: bool,
) -> bool {
    before.can_skip() && (reached_end || position_sec >= last_note_end_sec) && !skipped_notes
}

/// In single-screen mode no display window says that a party is on, and a phone's taps are no use of the computer: it counts
/// as on for this long after the app's start, a song loaded, queued or ended, or a phone's request or DJ action. A song
/// merely left loaded does not prolong it.
pub const PARTY_PAUSE: TimeDelta = TimeDelta::minutes(30);

/// The computer must not dim, blank, lock or sleep: while a song runs, and while the singers have a screen — a display window
/// open (between songs too: a party's screens must not go dark while the next song is picked) or, in single-screen mode, the
/// game over the DJ window. In single-screen mode also between the songs, until the party pauses for [`PARTY_PAUSE`].
/// Otherwise it dims and sleeps as usual.
///
/// - `singers_screen_shown`: a display window is open, or the single-screen game layer is up.
/// - `single_screen`: the DJ window is the party's only screen.
/// - `since_activity`: time since the party last did something.
pub fn keep_screens_awake(
    state: PlaybackState,
    singers_screen_shown: bool,
    single_screen: bool,
    since_activity: TimeDelta,
) -> bool {
    singers_screen_shown || state.can_stop() || (single_screen && since_activity < PARTY_PAUSE)
}
