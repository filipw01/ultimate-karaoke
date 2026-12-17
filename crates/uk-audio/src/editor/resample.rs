use std::f64::consts::PI;

/// Samples on each side that a new one is made of.
const HALF: i64 = 32;

/// To another sample rate, with a windowed sinc. Sample 0 stays at 0, so nothing moves in time.
pub fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    let divisor = greatest_common_divisor(from, to);
    let (up, down) = (i64::from(to / divisor), i64::from(from / divisor));
    // Just below the lower of the two limits.
    let cutoff = (f64::from(to) / f64::from(from)).min(1.0) * 0.97;
    let filter = |phase: i64| -> Vec<f32> {
        let fraction = phase as f64 / up as f64;
        (1 - HALF..=HALF)
            .map(|k| {
                let t = k as f64 - fraction;
                let sinc = if t == 0.0 { 1.0 } else { (PI * cutoff * t).sin() / (PI * cutoff * t) };
                let window = 0.5 + 0.5 * (PI * t / (HALF as f64 + 1.0)).cos();
                (cutoff * sinc * window) as f32
            })
            .collect()
    };
    let filters: Vec<Vec<f32>> = (0..up).map(filter).collect();

    let at = |index: i64| usize::try_from(index).ok().and_then(|i| samples.get(i)).copied().unwrap_or(0.0);
    (0..samples.len() as i64 * up / down)
        .map(|n| {
            let (index, phase) = (n * down / up, n * down % up);
            filters[phase as usize].iter().zip(index + 1 - HALF..).map(|(f, i)| f * at(i)).sum()
        })
        .collect()
}

fn greatest_common_divisor(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { greatest_common_divisor(b, a % b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_time_and_level() {
        let tone =
            |rate: f64, n: usize| -> Vec<f32> { (0..n).map(|i| (2.0 * PI * 997.0 * i as f64 / rate).sin() as f32).collect() };
        let resampled = resample(&tone(44100.0, 44100), 44100, 48000);
        assert_eq!(48000, resampled.len());
        let expected = tone(48000.0, 48000);
        let errors = resampled[100..47900].iter().zip(&expected[100..47900]).map(|(a, b)| (a - b).abs());
        let worst = errors.fold(0.0, f32::max);
        assert!(worst < 1e-3, "{worst}");
    }
}
