use serde::{Deserialize, Serialize};

/// How much of the lyrics the singers see: a party rule the host sets on a slider, before loading or live, kept from song to
/// song. Each step hides at least as many words of a line as the one before; which words:
/// [`lyrics_mask`](super::lyrics_mask).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LyricsHiding {
    /// Every word shows.
    #[default]
    None,
    LastWord,
    /// The last word and every third word (3rd, 6th, …) of each line.
    EveryThirdWord,
    /// The last word and every other word (2nd, 4th, …) of each line.
    EveryOtherWord,
    AllButFirstWord,
    All,
}

impl LyricsHiding {
    pub const STEPS: [Self; 6] =
        [Self::None, Self::LastWord, Self::EveryThirdWord, Self::EveryOtherWord, Self::AllButFirstWord, Self::All];

    /// The slider's number, 0–5.
    pub fn step(self) -> u8 {
        self as u8
    }

    pub fn from_step(step: u8) -> Option<Self> {
        Self::STEPS.get(usize::from(step)).copied()
    }
}
