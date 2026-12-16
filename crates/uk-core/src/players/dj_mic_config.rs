use serde::{Deserialize, Serialize};

use super::player_config::{default_gain, default_threshold};
use super::{MicBinding, PlayerConfig};

/// The DJ's announcement mic: heard on the game output while no song runs. Any input, also one a player sings on — the
/// two are never open at the same time. Persisted; on/off is not (the app always starts with it off).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DjMicConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic: Option<MicBinding>,
    /// Input gain 0.01–10, as a player's ([`input_gain_scale`](super::input_gain_scale)).
    #[serde(default = "default_gain")]
    pub input_gain: f64,
    /// Noise gate on block RMS (linear, post-gain), as a player's: keeps room noise off the speaker.
    #[serde(default = "default_threshold")]
    pub threshold: f64,
    /// Level on the speaker, 0–1.
    #[serde(default = "default_gain")]
    pub volume: f64,
}

impl Default for DjMicConfig {
    fn default() -> Self {
        Self {
            mic: None,
            input_gain: PlayerConfig::DEFAULT_GAIN,
            threshold: PlayerConfig::DEFAULT_THRESHOLD,
            volume: PlayerConfig::DEFAULT_GAIN,
        }
    }
}
