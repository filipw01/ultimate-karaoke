use super::StereoAudio;

/// One track of the song, in memory.
pub struct Stem {
    pub channels: [Vec<f32>; 2],
    /// Both channels averaged: what the time stretch compares.
    pub mono: Vec<f32>,
}

impl Stem {
    pub fn new(channels: [Vec<f32>; 2]) -> Self {
        let mono = channels[0].iter().zip(&channels[1]).map(|(l, r)| 0.5 * (l + r)).collect();
        Self { channels, mono }
    }
}

impl From<StereoAudio> for Stem {
    fn from(audio: StereoAudio) -> Self {
        Self::new(audio.channels)
    }
}

/// Stems that play together (voice and instruments, or the one original), all at the output's rate.
pub struct Song {
    pub rate: u32,
    pub stems: Vec<Stem>,
}

impl Song {
    pub fn new(rate: u32, stems: Vec<Stem>) -> Self {
        Self { rate, stems }
    }

    /// The longest stem's.
    pub fn frames(&self) -> i64 {
        self.stems.iter().map(|s| s.mono.len()).max().unwrap_or(0) as i64
    }
}
