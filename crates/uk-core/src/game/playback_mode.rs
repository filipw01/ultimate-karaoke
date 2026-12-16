use serde::{Deserialize, Serialize};

/// Optional party rules applied to the live lyrics and playback speed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackMode {
    #[default]
    Normal,
    NoLyrics,
    FirstWord,
    WordBlackout,
    SpeedRound,
}
