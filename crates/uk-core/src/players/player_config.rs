use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::mix_scale;
use crate::game::Difficulty;
use crate::localization::text;

/// Which channel of an input device a player sings into.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MicChannelSide {
    #[default]
    Left,
    Right,
    Mono,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicBinding {
    /// The device's name: stable across re-plugging.
    pub device_id: String,
    #[serde(default)]
    pub channel: MicChannelSide,
}

impl MicBinding {
    pub fn new(device_id: impl Into<String>, channel: MicChannelSide) -> Self {
        Self { device_id: device_id.into(), channel }
    }

    /// Two players cannot share an input: same device and same side, or either one on Mono (which uses both sides).
    /// Left and Right of one dongle are two separate singers.
    pub fn conflicts_with(&self, other: &Self) -> bool {
        use MicChannelSide::Mono;
        self.device_id == other.device_id && (self.channel == other.channel || self.channel == Mono || other.channel == Mono)
    }
}

/// The colour a microphone is drawn in on the TV (D22). Saved as its key, `"blue"` ….
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MicColor {
    Blue,
    Red,
    Yellow,
    Green,
    Violet,
    Orange,
    White,
    Pink,
    Purple,
    Teal,
}

impl MicColor {
    pub const ALL: [Self; 10] = [
        Self::Blue,
        Self::Red,
        Self::Yellow,
        Self::Green,
        Self::Violet,
        Self::Orange,
        Self::White,
        Self::Pink,
        Self::Purple,
        Self::Teal,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Red => "red",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Violet => "violet",
            Self::Orange => "orange",
            Self::White => "white",
            Self::Pink => "pink",
            Self::Purple => "purple",
            Self::Teal => "teal",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|color| color.key() == key)
    }
}

/// What tells two microphones of one colour apart on the TV (D22).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MicMark {
    #[default]
    Plain,
    Striped,
    Dotted,
    Ring,
}

impl MicMark {
    pub const ALL: [Self; 4] = [Self::Plain, Self::Striped, Self::Dotted, Self::Ring];

    pub fn is_plain(&self) -> bool {
        *self == Self::Plain
    }
}

/// One of the player slots, which is a microphone (D22): its device and sound, and its name, colour and mark,
/// which a household sets up once. Persisted as a settings document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerConfig {
    pub id: i32,
    #[serde(default)]
    /// Legacy slot selection. Sofa availability comes from connected devices and the evening state.
    pub active: bool,
    /// Who holds this microphone now; `None`: nobody named, they sing as the microphone ([`screen_name`](Self::screen_name)).
    /// Kept with every score in the history, where a person is found by this name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub singer_name: Option<String>,
    /// The microphone's name ("Red, taped"); `None`: "Microphone 1" … ([`mic_label`](Self::mic_label)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic_name: Option<String>,
    /// A [`MicColor`] key, chosen; a new slot has [`COLORS`](Self::COLORS) by its number. Read with
    /// [`mic_color`](Self::mic_color).
    pub color: String,
    #[serde(default, skip_serializing_if = "MicMark::is_plain")]
    pub mark: MicMark,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic: Option<MicBinding>,
    /// Input gain 0.01–10 (edited in dB, [`input_gain_scale`](super::input_gain_scale)), applied before the gate.
    #[serde(default = "default_gain")]
    pub input_gain: f64,
    /// Noise gate on block RMS (linear, post-gain); edited in dB.
    #[serde(default = "default_threshold")]
    pub threshold: f64,
    /// Saved part of [`mix`](Self::mix) up to 100 %: 0–1 (older settings may hold up to 2; read as 1).
    #[serde(default = "default_gain")]
    pub mix_gain: f64,
    /// Saved part of [`mix`](Self::mix) above 100 %: a factor from 1.
    #[serde(default = "default_boost")]
    pub mix_boost: f64,
    /// Mic removed from the speaker mix during a song (Game Player mute; scoring unaffected).
    #[serde(default)]
    pub mix_muted: bool,
    /// How exactly this singer's pitch must match. `None` until the singer picks one: see [`difficulty`](Self::difficulty).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<Difficulty>,
    /// Calibrate's results per game output: ms from the tone leaving the app until the pitch analysis recognised it.
    /// Speakers differ by hundreds of ms (cable vs Bluetooth), so each keeps its own; on an output without one the mic
    /// delay is an estimate ([`latency_model::mic_delay`](crate::timing::latency_model::mic_delay)).
    #[serde(default)]
    pub calibrations: BTreeMap<String, f64>,
    /// Settings before per-output calibration: the one result. Read by [`migrated`](Self::migrated), never written again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibrated_total_ms: Option<f64>,
    /// Settings before per-output calibration: the output it was measured on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibration_output_key: Option<String>,
}

pub(super) fn default_gain() -> f64 {
    PlayerConfig::DEFAULT_GAIN
}

pub(super) fn default_boost() -> f64 {
    1.0
}

pub(super) fn default_threshold() -> f64 {
    PlayerConfig::DEFAULT_THRESHOLD
}

impl PlayerConfig {
    /// The most who sing one song.
    pub const MAX_PLAYERS: i32 = 8;

    /// So many slots are always there, set up or not; the others only once somebody added them.
    pub const ALWAYS_THERE: i32 = 4;

    /// Input gain and monitor mix of a new player: 80 %, headroom for loud singers and a quieter monitor.
    pub const DEFAULT_GAIN: f64 = 0.8;

    /// ≈ −50 dBFS.
    pub const DEFAULT_THRESHOLD: f64 = 0.003;

    /// Longest singer name kept: it shows beside the score on the displays.
    pub const MAX_NAME_LENGTH: usize = 24;

    pub const COLORS: [&str; Self::MAX_PLAYERS as usize] =
        ["blue", "red", "green", "yellow", "purple", "orange", "teal", "white"];

    /// The slot as it is before anyone set it up. `id` is 1–8.
    pub fn new(id: i32) -> Self {
        Self {
            id,
            active: id <= 2,
            singer_name: None,
            mic_name: None,
            mark: MicMark::Plain,
            color: Self::COLORS[(id - 1).rem_euclid(Self::COLORS.len() as i32) as usize].to_owned(),
            mic: None,
            input_gain: Self::DEFAULT_GAIN,
            threshold: Self::DEFAULT_THRESHOLD,
            mix_gain: Self::DEFAULT_GAIN,
            mix_boost: 1.0,
            mix_muted: false,
            difficulty: None,
            calibrations: BTreeMap::new(),
            calibrated_total_ms: None,
            calibration_output_key: None,
        }
    }

    /// The singer's name, else "Player 1" … in the interface's language (not stored).
    pub fn name(&self) -> String {
        self.singer_name.clone().unwrap_or_else(|| text::format("player.name", "Player {0}", &[self.id.into()]))
    }

    /// The microphone as the TV names it: its name, else "Microphone 1" … in the interface's language (not stored).
    pub fn mic_label(&self) -> String {
        self.mic_name.clone().unwrap_or_else(|| text::format("player.mic_name", "Microphone {0}", &[self.id.into()]))
    }

    /// Who sings into it, as the TV shows it: the one who holds it, else the microphone itself (D22).
    pub fn screen_name(&self) -> String {
        self.singer_name.clone().unwrap_or_else(|| self.mic_label())
    }

    /// The chosen colour; a key that is not one of [`MicColor`]: the slot's colour by its number.
    pub fn mic_color(&self) -> MicColor {
        let by_number = || MicColor::from_key(Self::COLORS[(self.id - 1).rem_euclid(Self::COLORS.len() as i32) as usize]);
        MicColor::from_key(&self.color).or_else(by_number).unwrap_or(MicColor::Blue)
    }

    pub fn with_color(self, color: MicColor) -> Self {
        Self { color: color.key().to_owned(), ..self }
    }

    /// A typed singer name as kept: trimmed, spaces inside collapsed, at most [`MAX_NAME_LENGTH`](Self::MAX_NAME_LENGTH)
    /// characters. Blank: `None`.
    pub fn clean_name(name: &str) -> Option<String> {
        clean_name(name, Self::MAX_NAME_LENGTH)
    }

    /// Level of this mic on the speaker, 0 to [`mix_scale::max_gain`]; scoring does not see it.
    pub fn mix(&self) -> f64 {
        mix_scale::join(self.mix_gain, self.mix_boost)
    }

    pub fn with_mix(self, gain: f64) -> Self {
        let (mix_gain, mix_boost) = mix_scale::split(gain);
        Self { mix_gain, mix_boost, ..self }
    }

    /// This player's difficulty: Easy until the singer picks one.
    pub fn difficulty(&self) -> Difficulty {
        self.difficulty.unwrap_or_default()
    }

    /// The Game Player's mute is for the song only: in the Audio Input mic test the mic is always heard.
    pub fn muted_in_monitor(&self, during_song: bool) -> bool {
        during_song && self.mix_muted
    }

    pub fn calibration_for(&self, output_key: &str) -> Option<f64> {
        self.calibrations.get(output_key).copied()
    }

    pub fn with_calibration(mut self, output_key: &str, total_ms: f64) -> Self {
        self.calibrations.insert(output_key.to_owned(), total_ms);
        self
    }

    /// Moves an old single calibration to its output.
    pub fn migrated(mut self) -> Self {
        if let (Some(total_ms), Some(output_key)) = (self.calibrated_total_ms.take(), self.calibration_output_key.take()) {
            self.calibrations.entry(output_key).or_insert(total_ms);
        }

        self
    }
}

/// A typed name in single spaces, cut to `max_length` characters; `None` if nothing is left.
pub(crate) fn clean_name(name: &str, max_length: usize) -> Option<String> {
    let clean = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let kept: String = clean.chars().take(max_length).collect();
    let kept = kept.trim_end();
    (!kept.is_empty()).then(|| kept.to_owned())
}
