use serde::{Deserialize, Serialize};
use uk_core::players::{NextSinger, Who};

/// The switches of [`crate::GameCommand`] as they are.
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

/// One singer of a song, as the page shows and sends them: a name of tonight's, or a microphone's (1–4) unnamed voice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneNamed {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mic: Option<i32>,
    /// In a duet: 0 or 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<usize>,
}

impl PhoneNamed {
    /// `None`: a phone sent neither a name nor a microphone, or both.
    pub fn singer(self) -> Option<NextSinger> {
        let who = match (self.name, self.mic) {
            (Some(name), None) if !name.is_empty() && name.len() <= 200 => Who::Name(name),
            (None, Some(mic)) => Who::Voice(mic),
            _ => return None,
        };
        Some(NextSinger { who, voice: self.voice })
    }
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
