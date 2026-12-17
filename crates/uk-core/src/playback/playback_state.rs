use serde::{Deserialize, Serialize};

/// Transport state of the game channel. The game view only observes it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaybackState {
    /// No song loaded.
    #[default]
    Idle,
    /// Song loaded and media ready; the game view shows its start view.
    Loaded,
    /// "Get ready" title screen.
    Preview,
    /// 3-2-1 running; media not started.
    Countdown,
    Playing,
    Paused,
    /// Song finished or stopped; score screen visible. Song stays loaded.
    Score,
}

/// What moves the state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaybackEvent {
    /// A song is loaded and its media ready.
    SongLoaded,
    /// The song is gone: another one starts loading (the game view must not keep the old score or title screen, and Play
    /// must not be possible until `SongLoaded`), or loading failed or was cancelled.
    SongUnloaded,
    Home,
    GetReady,
    Play,
    /// The 3-2-1 is over.
    CountdownDone,
    /// The countdown was called off: nothing was sung, so no score screen.
    CountdownCancelled,
    Pause,
    Resume,
    /// The DJ's Stop, or the end of the song. The player's own end-of-file counts only while playing or paused: one that
    /// arrives late, in the countdown of a replay, is not a Stop.
    Stop,
}

impl PlaybackState {
    /// The state after `event`, or `None` when the event is not allowed now and changes nothing.
    ///
    /// Left to the caller, because it takes time or needs more than the state: from `Score`, `Home`, `GetReady` and
    /// `Play` first rewind the song (the event follows when that worked, so a failure stays in `Score`), and while such
    /// a rewind or a load runs, Play is refused.
    pub fn after(self, event: PlaybackEvent) -> Option<Self> {
        use PlaybackEvent::*;
        let (allowed, next) = match event {
            SongLoaded => (!self.can_stop(), Self::Loaded),
            SongUnloaded => (!self.can_stop(), Self::Idle),
            Home => (self.can_home(), Self::Loaded),
            GetReady => (self.can_get_ready(), Self::Preview),
            Play => (self.can_play(), Self::Countdown),
            CountdownDone => (self == Self::Countdown, Self::Playing),
            CountdownCancelled => (self == Self::Countdown, Self::Loaded),
            Pause => (self.can_pause(), Self::Paused),
            Resume => (self.can_resume(), Self::Playing),
            Stop => (self.can_stop(), Self::Score),
        };
        allowed.then_some(next)
    }
}
