/// How finely the editor draws the waveform.
pub const PEAKS_PER_SEC: u32 = 750;

/// The loudest sample (0–1) of each 1/750 s. The editor draws the left channel.
pub fn peaks(samples: &[f32], rate: u32) -> Vec<f32> {
    let count = (samples.len() * PEAKS_PER_SEC as usize).div_ceil(rate as usize);
    let start = |peak: usize| (peak as u128 * samples.len() as u128 / count as u128) as usize;
    (0..count).map(|n| samples[start(n)..start(n + 1)].iter().fold(0f32, |peak, s| peak.max(s.abs()))).collect()
}
