use std::sync::{Arc, Mutex};

use uk_core::playback::GameClock;
use uk_media::{MediaPlan, MediaState};

use super::loader::{LoadError, Loader};
use crate::lock;
use crate::ports::SongPlayer;

type Clock = Arc<dyn GameClock + Send + Sync>;

/// The song in a loader's channel, for the stage.
pub(super) struct ChannelSong {
    loader: Arc<Loader>,
    number: u64,
    plan: MediaPlan,
    /// Another one after the file was loaded again.
    clock: Mutex<Clock>,
}

impl ChannelSong {
    /// `None` if the channel is empty.
    pub fn new(loader: Arc<Loader>, number: u64) -> Option<Self> {
        let (plan, clock) = (loader.channel.plan()?, loader.channel.clock()?);
        Some(Self { loader, number, plan, clock: Mutex::new(clock) })
    }

    fn clock(&self) -> Clock {
        lock(&self.clock).clone()
    }
}

impl GameClock for ChannelSong {
    fn position_sec(&self) -> f64 {
        self.clock().position_sec()
    }

    fn is_running(&self) -> bool {
        self.clock().is_running()
    }

    fn speed(&self) -> f64 {
        self.clock().speed()
    }
}

impl SongPlayer for ChannelSong {
    fn play(&self) {
        self.loader.channel.play();
    }

    fn pause(&self) {
        self.loader.channel.pause();
    }

    fn set_speed(&self, speed: f64) {
        self.loader.channel.set_speed(speed);
    }

    fn seek(&self, sec: f64) {
        self.loader.channel.seek(sec);
    }

    /// Stopped in the middle, the file is only paused. Played to its very end, mpv has closed it and cannot seek in it:
    /// then it is loaded again. The error is empty if another song took its place meanwhile.
    fn rewind(&self) -> Result<(), String> {
        let channel = &self.loader.channel;
        if matches!(channel.state(), MediaState::Ready | MediaState::Playing | MediaState::Paused | MediaState::Buffering) {
            // Where the file began when it was loaded: at `#START`.
            channel.seek(self.plan.audio.options.start_sec - self.plan.audio_origin_sec());
            return Ok(());
        }
        log::info!("The song's file has ended: loading it again");
        self.loader.load_again(self.number).map_err(|error| match error {
            LoadError::Cancelled => String::new(),
            LoadError::Failed(problem) => problem.reasons.join("\n"),
        })?;
        if let Some(clock) = channel.clock() {
            *lock(&self.clock) = clock;
        }
        Ok(())
    }

    fn length_sec(&self) -> Option<f64> {
        self.loader.channel.duration_sec().map(|sec| sec - self.plan.audio_origin_sec())
    }
}
