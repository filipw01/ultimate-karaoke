//! Playback for Ultimate Karaoke, ported from Ultrastar DJ's `UltrastarDJ.Media` (see `PORTING.md`).
//!
//! - [`MediaChannel`]: one output path (the game's speakers, the DJ's headphones, background music) with the players of
//!   its song. This is what the app uses.
//! - [`resolve`]: what plays for a song, the six media cases. Pure.
//! - [`MediaGameClock`] and [`ClockFollower`]: the time of the song, and what keeps the picture with it.
//! - [`FrameBus`]: the decoded picture for the places that show it.
//! - [`youtube`]: one lookup per song, and the streams read in pieces.
//! - [`mpv`]: the player behind the [`MediaPlayer`] trait, over libmpv loaded at run time.
//!
//! `README.md` shows how the app calls it.

mod channel;
mod clock;
mod follower;
mod frames;
pub mod mpv;
pub mod outputs;
mod plan;
mod playback_error;
mod player;
mod sound_position;
mod types;
#[cfg(windows)]
mod windows;
pub mod youtube;

pub use channel::{AHEAD_LOOP_SEC, ChannelKind, MediaChannel, PictureState};
pub use clock::{ClockInput, MediaGameClock};
pub use follower::{ClockFollower, Correction, FollowRule, Moment};
pub use frames::{Frame, FrameBus, FrameEvent, FrameSource, MAX_HEIGHT, MAX_WIDTH, Subscription, target_size};
pub use plan::{MediaPlan, MediaRole, SongMedia, StaticBackground, VideoGapMode, resolve};
pub use playback_error::PlaybackError;
pub use player::{MediaPlayer, PlayerEvent, PlayerEvents, PlayerFactory, Report, TOO_SLOW};
pub use sound_position::SoundPosition;
pub use types::{Cancel, LoadOptions, MediaError, MediaSource, MediaState, OutputDevice};

use std::sync::{Mutex, MutexGuard, PoisonError};

/// A thread that panicked while holding a lock must not take the party down with it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
