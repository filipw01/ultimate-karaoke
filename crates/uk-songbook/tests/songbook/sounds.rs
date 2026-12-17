//! Sound files for the tests with the real ffmpeg. Without one on this computer they say so and pass.

use std::path::{Path, PathBuf};

use uk_store::SidecarLocator;

pub fn ffmpeg() -> Option<PathBuf> {
    let found = SidecarLocator::in_folders([]).ffmpeg();
    if found.is_none() {
        eprintln!("skipped: no ffmpeg");
    }
    found
}

/// A tone as a plain WAV, 8 kHz mono: enough for ffmpeg, small on the disk.
pub fn tone(path: &Path, frequency_hz: f64, length_sec: u32) {
    const RATE_HZ: u32 = 8000;
    let count = RATE_HZ * length_sec;
    let mut wav = Vec::new();
    let mut text = |text: &str, numbers: &[u32]| {
        wav.extend(text.as_bytes());
        wav.extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
    };
    text("RIFF", &[36 + count * 2]);
    text("WAVE", &[]);
    // PCM with one channel, and two bytes of 16 bits each
    text("fmt ", &[16, 1 | 1 << 16, RATE_HZ, RATE_HZ * 2, 2 | 16 << 16]);
    text("data", &[count * 2]);
    let at = |i: u32| (f64::from(i) * frequency_hz / f64::from(RATE_HZ) * std::f64::consts::TAU).sin() * 8000.0;
    wav.extend((0..count).flat_map(|i| (at(i) as i16).to_le_bytes()));
    std::fs::write(path, wav).unwrap();
}
