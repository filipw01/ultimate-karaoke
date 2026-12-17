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

/// One of the four fixed player slots. Persisted as a settings document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerConfig {
    pub id: i32,
    #[serde(default)]
    pub active: bool,
    /// Who sings on this slot, as the DJ named them; `None`: unnamed. Kept with every score in the
    /// history, where a person is found by this name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub singer_name: Option<String>,
    /// Colour key (blue/red/green/yellow).
    pub color: String,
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
    /// How exactly this singer's pitch must match. `None` until the DJ picks one: see [`difficulty`](Self::difficulty).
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
    pub const MAX_PLAYERS: i32 = 4;

    /// Input gain and monitor mix of a new player: 80 %, headroom for loud singers and a quieter monitor.
    pub const DEFAULT_GAIN: f64 = 0.8;

    /// ≈ −50 dBFS.
    pub const DEFAULT_THRESHOLD: f64 = 0.003;

    /// Longest singer name kept: it shows beside the score on the displays.
    pub const MAX_NAME_LENGTH: usize = 24;

    pub const COLORS: [&str; 4] = ["blue", "red", "green", "yellow"];

    /// The slot as it is before anyone set it up. `id` is 1–4.
    pub fn new(id: i32) -> Self {
        Self {
            id,
            active: id <= 2,
            singer_name: None,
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

    /// This player's difficulty: Easy until the DJ picks one.
    pub fn difficulty(&self) -> Difficulty {
        self.difficulty.unwrap_or_default()
    }

    /// This player's difficulty, or `app_wide` while they have none of their own.
    pub fn difficulty_or(&self, app_wide: Difficulty) -> Difficulty {
        self.difficulty.unwrap_or(app_wide)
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
