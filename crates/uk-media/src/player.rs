use std::sync::Arc;

use crate::frames::FrameSource;
use crate::types::{Cancel, LoadOptions, MediaError, MediaSource, MediaState, OutputDevice};

/// The message of a load in which nothing arrived. [`crate::PlaybackError`] knows it.
pub const TOO_SLOW: &str = "load took too long: nothing arrived within 60 s";

/// Where a player was, and how long ago it said so.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Report {
    pub position_sec: f64,
    pub age_sec: f64,
}

impl Report {
    /// Where it is now, if it plays at this speed.
    pub fn now_sec(&self, speed: f64) -> f64 {
        self.position_sec + self.age_sec * speed
    }
}

/// One media pipeline: one libmpv instance. Every call may come from any thread. Dropping it ends it and waits for
/// that (up to some hundred milliseconds).
pub trait MediaPlayer: Send + Sync {
    /// Its role in the logs (`game-audio`, `preview-visual`).
    fn name(&self) -> &str;

    /// Opens `source`, paused. Blocks until it is [`MediaState::Ready`]: loaded, and for YouTube enough of it cached to
    /// start. Another load or [`MediaPlayer::unload`] ends it with [`MediaError::Cancelled`].
    fn load(&self, source: &MediaSource, options: &LoadOptions, cancel: &Cancel) -> Result<(), MediaError>;

    fn play(&self);
    fn pause(&self);
    /// Stops and closes the file. The player can load again.
    fn unload(&self);
    fn seek(&self, position_sec: f64);

    /// Position inside the file (not game time), as mpv last reported it.
    fn position_sec(&self) -> f64;
    /// The same with its age. mpv reports a video's position once per frame and an mp3's about every 60 ms, so whoever
    /// compares two players has to know how old it is.
    fn report(&self) -> Report {
        Report { position_sec: self.position_sec(), age_sec: 0.0 }
    }
    fn duration_sec(&self) -> Option<f64>;
    fn state(&self) -> MediaState;

    /// 0–1, mpv's own (cubic) curve.
    fn volume(&self) -> f64;
    fn set_volume(&self, volume: f64);
    fn set_muted(&self, muted: bool);

    /// Whether a [`LoadOptions::second_audio`] plays too.
    fn has_second_audio(&self) -> bool;
    /// How loud the first and the second sound file are in their mix: factors of the amplitude, 0–1. Heard after some
    /// tenths of a second.
    fn set_mix(&self, first: f64, second: f64);

    /// 1 is normal; the pitch stays.
    fn speed(&self) -> f64;
    /// Does not wait: mpv rebuilds its tempo filter for a new speed.
    fn set_speed(&self, speed: f64);

    /// mpv's `audio-device`; a loaded song moves too.
    fn audio_device(&self) -> String;
    fn set_audio_device(&self, id: &str);
    /// Puts the stereo signal on channels `offset` and `offset + 1` of an output with `total` channels. (2, 0) is plain
    /// stereo.
    fn set_channel_routing(&self, total: u32, offset: u32);

    /// Loudness now, 0–1 (RMS), before volume and gain.
    fn level_rms(&self) -> f64;

    /// The outputs mpv can play on, the system default first.
    fn list_audio_devices(&self) -> Vec<OutputDevice>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerEvent {
    State(MediaState),
    /// Playing failed, or a load did. The raw message; for people: [`crate::PlaybackError::explain`].
    Error(String),
    /// Played to the end.
    Ended,
}

/// Called on a player's own threads while it holds its locks: pass the event on and return.
pub type PlayerEvents = Arc<dyn Fn(PlayerEvent) + Send + Sync>;

/// Makes the players of a channel.
pub trait PlayerFactory: Send + Sync {
    /// With `picture` the player decodes video and puts its frames there.
    fn create(&self, name: &str, picture: Option<FrameSource>, events: PlayerEvents) -> Result<Arc<dyn MediaPlayer>, MediaError>;
}
