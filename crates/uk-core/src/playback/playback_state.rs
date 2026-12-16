use serde::{Deserialize, Serialize};

/// Transport state of the game channel. Owned by the playback service; beamers only observe it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaybackState {
    /// No song loaded.
    #[default]
    Idle,
    /// Song loaded and media ready; nothing shown on beamers yet.
    Loaded,
    /// "Get ready" title screen on the beamers.
    Preview,
    /// 3-2-1 running on the beamers; media not started.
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
    /// The song is gone: another one starts loading (the displays must not keep the old score or title screen, and Play
    /// must not be possible until `SongLoaded`), or loading failed or was cancelled.
    SongUnloaded,
    Home,
    GetReady,
    Play,
    /// The first beamer finished its 3-2-1.
    CountdownDone,
    /// The countdown was called off: nothing was sung, so no score screen.
    CountdownCancelled,
    Pause,
    Resume,
    /// The DJ's Stop, the end of the song, or a beamer that closed while the song ran. The player's own end-of-file
    /// counts only while playing or paused: one that arrives late, in the countdown of a replay, is not a Stop.
    Stop,
}

impl PlaybackState {
    /// The state after `event`, or `None` when the event is not allowed now and changes nothing.
    ///
    /// Left to the caller, because it takes time or needs more than the state: from `Score`, `Home`, `GetReady` and
    /// `Play` first rewind the song (the event follows when that worked, so a failure stays in `Score`), and while such
    /// a rewind or a load runs, Play is refused. `any_display_open` is also true in single-screen mode, whose display
    /// opens with the song.
    pub fn after(self, event: PlaybackEvent, any_display_open: bool) -> Option<Self> {
        use PlaybackEvent::*;
        let (allowed, next) = match event {
            SongLoaded => (!self.can_stop(), Self::Loaded),
            SongUnloaded => (!self.can_stop(), Self::Idle),
            Home => (self.can_home(), Self::Loaded),
            GetReady => (self.can_get_ready(any_display_open), Self::Preview),
            Play => (self.can_play(any_display_open), Self::Countdown),
            CountdownDone => (self == Self::Countdown, Self::Playing),
            CountdownCancelled => (self == Self::Countdown, Self::Loaded),
            Pause => (self.can_pause(), Self::Paused),
            Resume => (self.can_resume(), Self::Playing),
            Stop => (self.can_stop(), Self::Score),
        };
        allowed.then_some(next)
    }
}
