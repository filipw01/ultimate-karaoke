//! The controls every phone has (rule 9 of `docs/ui`, step S3): today's DJ commands, and what the DJ page did not have:
//! starting a song again, skipping it, seeking back, hiding the notes and the points, and keeping the switches for the
//! next songs.

use serde::Serialize;
use uk_core::players::{NextSinger, Who};

/// What the DJ commands do not cover.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GameCommand {
    /// The song that runs, from its start.
    Restart,
    /// The song that runs ends; the next one comes.
    SkipSong,
    /// To this game time, back as well as forward.
    SeekTo(f64),
    /// Only the words, still scored.
    HideNotes(bool),
    /// Shown at the end only.
    HidePoints(bool),
    /// Speed, speed round and hiding stay for the next songs instead of going back with each.
    Keep(bool),
    /// "Everything": the app's output volume, songs, the music between them and the voices, 0–1.
    SetVolume(f64),
}

/// The switches of [`GameCommand`] as they are.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSwitches {
    pub notes_hidden: bool,
    pub points_hidden: bool,
    pub keep: bool,
    /// The app's output volume, 0–1.
    pub volume: f64,
}

impl Default for GameSwitches {
    fn default() -> Self {
        Self { notes_hidden: false, points_hidden: false, keep: false, volume: 1.0 }
    }
}

/// One singer of a queued song, as the page shows them: a name of tonight's, or a microphone's unnamed voice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneNamed {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mic: Option<i32>,
    /// In a duet: 0 or 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<usize>,
}

impl From<&NextSinger> for PhoneNamed {
    fn from(singer: &NextSinger) -> Self {
        let (name, mic) = match &singer.who {
            Who::Name(name) => (Some(name.clone()), None),
            Who::Voice(mic) => (None, Some(*mic)),
        };
        Self { name, mic, voice: singer.voice }
    }
}
