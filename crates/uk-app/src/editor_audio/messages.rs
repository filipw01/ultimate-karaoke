//! What the page and the editor's sound say to each other; `packages/editor/src/core-audio.ts` has the same types. Change
//! both together. Times are in ms, those of the clock on the core's ([`core_now_ms`](crate::core_now_ms)).

use serde::{Deserialize, Serialize};

/// What is heard: the song's vocals, the vocals with the cleanup, the full mix, or the music without the voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Vocals,
    Edited,
    Original,
    Instrumental,
}

/// Where the engine gives the sources the song has.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Addresses {
    #[serde(default)]
    pub vocals: Option<String>,
    #[serde(default)]
    pub edited: Option<String>,
    #[serde(default)]
    pub original: Option<String>,
    #[serde(default)]
    pub instrumental: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    /// Of the longest source.
    pub duration_ms: f64,
}

/// What takes effect at once. In the page's order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum EditorCommand {
    Play,
    Pause,
    Seek { ms: f64 },
    Loop { r#loop: Option<SongRange> },
    Speed { speed: f64 },
    Mix { mix: Mix },
    Plan { plan: AudioPlan },
    Scrub { ms: Option<f64> },
    Tone { pitch: Option<f64>, length_ms: Option<f64> },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SongRange {
    pub start_ms: f64,
    pub end_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Mix {
    pub source: Source,
    pub song: f64,
    pub tones: f64,
    pub clicks: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AudioPlan {
    pub tones: Vec<NoteTone>,
    pub clicks: Vec<PlanClick>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct NoteTone {
    pub start_ms: f64,
    pub end_ms: f64,
    /// MIDI, 60 = C4.
    pub pitch: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PlanClick {
    pub at_ms: f64,
    pub accent: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum EditorMessage {
    Playback(PlaybackMessage),
    Microphone(MicrophoneMessage),
}

/// What is heard when. About 20 a second while it plays, and one at once after each jump.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PlaybackMessage {
    pub playing: bool,
    pub at_ms: f64,
    /// Below 0 in a recording's lead-in, as long as it is before the song.
    pub position_ms: f64,
    pub speed: f64,
    /// The one it goes round in now.
    pub r#loop: Option<SongRange>,
    /// Counts the jumps.
    pub jump: u32,
    /// When the last one is heard.
    pub jump_at_ms: f64,
}

/// About 30 a second while a microphone is open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MicrophoneMessage {
    pub level: f64,
    pub overloaded: bool,
    /// What the game would score: MIDI, smoothed, whole. `None`: nobody sings, or a passage is recorded.
    pub note: Option<f64>,
    /// As it was sung right then: MIDI with its fraction.
    pub pitch: Option<f64>,
    /// What the singer heard of the song when they sang this.
    pub song_ms: Option<f64>,
    /// It was unplugged; nothing follows.
    pub lost: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Microphone {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}
