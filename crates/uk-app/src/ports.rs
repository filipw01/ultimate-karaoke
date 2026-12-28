//! What the services here need from others.

use uk_audio::mics::MicPace;
use uk_core::playback::GameClock;
use uk_core::players::PlayerConfig;
use uk_core::screens::MicReading;
use uk_core::timing::OutputKind;
use uk_store::documents::ChannelOutput;

/// The song on stage, loaded. All but [`rewind`](Self::rewind) return at once.
pub trait SongPlayer: GameClock + Send + Sync {
    fn play(&self);
    fn pause(&self);
    fn set_speed(&self, speed: f64);
    /// Game time.
    fn seek(&self, sec: f64);
    /// Back to the start after a song. A file that played to its very end may have to be loaded again, which takes as long
    /// as loading. The error is a text for the host.
    /// An empty error is not shown: the song is no longer wanted.
    fn rewind(&self) -> Result<(), String>;
    /// In game time; `None` while it is not known.
    fn length_sec(&self) -> Option<f64>;
}

/// The speakers, as the program that plays the songs (libmpv) knows them.
pub trait Speakers: Send + Sync {
    /// Those plugged in now, without the one called `auto`. `None`: the list could not be read this time.
    fn list(&self) -> Option<Vec<Speaker>>;
    /// The id of the one the system plays on now, where the system can be asked.
    fn system_default(&self) -> Option<String>;
    /// Plays a channel on this output, at this volume, from now on. Returns at once.
    fn route(&self, channel: Channel, output: &ChannelOutput);
}

#[derive(Debug, Clone, PartialEq)]
pub struct Speaker {
    /// libmpv's.
    pub id: String,
    pub name: String,
    pub kind: OutputKind,
    /// The sound server's name for it (Linux).
    pub sink: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Channel {
    /// The singers' speakers. The background music goes there too.
    Game,
}

/// What the stage needs of the microphones: the [`AudioDesk`](crate::desk::AudioDesk), or
/// [`RecordedMics`](crate::rehearsal::RecordedMics).
pub trait Microphones: Send + Sync {
    /// All of them, as they are set up now.
    fn players(&self) -> Vec<PlayerConfig>;
    /// [`latency_model::mic_delay`](uk_core::timing::latency_model::mic_delay) of a player on the game's output.
    fn mic_delay_ms(&self, player_id: i32) -> f64;
    /// Of the players who sing, those whose phone sends nothing just now. Asked for every pass.
    fn silent(&self) -> Vec<i32> {
        Vec::new()
    }
    /// Of the game's output. Asked for every pass.
    fn output_latency_ms(&self) -> f64;
    /// Opens the microphones of a song's singers, and lets them be heard. Can take seconds when one does not answer.
    fn start(&self, player_ids: &[i32]);
    /// What the open ones hear now.
    fn read(&self, readings: &mut Vec<MicReading>);
    /// How steady the open ones were since [`start`](Self::start), for checks.
    fn pace(&self) -> MicPace {
        MicPace::default()
    }
    fn stop(&self);
}
