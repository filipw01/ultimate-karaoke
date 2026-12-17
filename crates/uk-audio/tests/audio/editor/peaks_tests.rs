use uk_audio::editor::{PEAKS_PER_SEC, peaks};

#[test]
fn seven_hundred_and_fifty_a_second_each_the_loudest_of_its_stretch() {
    assert_eq!(750, PEAKS_PER_SEC);
    // 1.5 s at 44.1 kHz is 1,125 peaks of 58.8 samples.
    let mut samples = vec![0f32; 66_150];
    samples[0] = 0.25;
    samples[588] = -0.5; // the first of peak 10
    samples[66_149] = 1.0;
    let peaks = peaks(&samples, 44100);
    assert_eq!(1125, peaks.len());
    let loud: Vec<(usize, f32)> = peaks.iter().copied().enumerate().filter(|(_, p)| *p > 0.0).collect();
    assert_eq!(vec![(0, 0.25), (10, 0.5), (1124, 1.0)], loud);
}

#[test]
fn a_started_stretch_counts_and_nothing_is_lost() {
    // As `decodeWaveformPeaks` of the Creator Tool: ceil(duration · 750) peaks over all samples.
    let samples: Vec<f32> = (0..1000).map(|i| i as f32 / 1000.0).collect();
    let peaks = peaks(&samples, 48000);
    assert_eq!(16, peaks.len());
    assert_eq!(0.999, *peaks.last().unwrap());
    assert!(peaks.is_sorted());
    assert!(uk_audio::editor::peaks(&[], 48000).is_empty());
}
