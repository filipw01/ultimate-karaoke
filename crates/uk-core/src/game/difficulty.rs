use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    /// A party, not a contest.
    #[default]
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    /// Tolerance for octave-invariant matching (as TunePerfect and USDX).
    pub fn tolerance_semitones(self) -> f64 {
        match self {
            Self::Easy => 2.0,
            Self::Medium => 1.0,
            // With whole MIDI notes as input this requires the exact semitone.
            Self::Hard => 0.5,
        }
    }
}
