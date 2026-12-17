//! Port of `DspTests.cs`: YIN, the sample ring, the pipeline and its delay.

use uk_audio::dsp::{SampleRing, YinDetector};
use uk_audio::mics::{ANALYSIS_WINDOW, MicPipeline};
use uk_core::game::pitch_matching::hz_to_midi;
use uk_core::players::MicChannelSide::{Left, Mono, Right};

use crate::support::{Noise, interleave, pipeline, process, tone};

const RATE: f64 = 48000.0;

fn detect(window: &[f32]) -> (f64, f64) {
    YinDetector::new(ANALYSIS_WINDOW, RATE).detect(window)
}

fn sine(hz: f64) -> Vec<f32> {
    tone(hz, RATE, ANALYSIS_WINDOW, 0.5)
}

#[test]
fn detect_pure_sine_within_third_of_a_semitone() {
    // E2 (bass), C3, C4, A4, E5, C6 (soprano)
    for hz in [82.41, 130.81, 261.63, 440.0, 659.25, 1046.5] {
        let (found, clarity) = detect(&sine(hz));
        let cents = 1200.0 * (found / hz).log2();
        assert!(cents.abs() <= 33.0, "{hz} Hz: {cents} cents");
        assert!(clarity > 0.9, "{hz} Hz: clarity {clarity}");
    }
}

#[test]
fn detect_voice_like_harmonics_finds_fundamental_not_harmonic() {
    let mut window = vec![0f32; ANALYSIS_WINDOW];
    for (harmonic, amplitude) in [(1.0, 0.5), (2.0, 0.35), (3.0, 0.25), (4.0, 0.15)] {
        window.iter_mut().zip(tone(220.0 * harmonic, RATE, ANALYSIS_WINDOW, amplitude)).for_each(|(w, s)| *w += s);
    }
    let (found, _) = detect(&window);
    assert!((215.0..=225.0).contains(&found), "{found} Hz");
}

#[test]
fn detect_silence_returns_no_pitch() {
    let (found, clarity) = detect(&[0.0; ANALYSIS_WINDOW]);
    assert!(found == 0.0 || clarity < 0.5, "silence: {found} Hz, clarity {clarity}");
}

#[test]
fn detect_white_noise_low_clarity() {
    let mut noise = Noise(42);
    let window: Vec<f32> = (0..ANALYSIS_WINDOW).map(|_| noise.next() * 0.5).collect();
    let (_, clarity) = detect(&window);
    assert!(clarity < 0.9, "noise clarity {clarity}");
}

#[test]
fn hz_to_midi_round_trips_with_detector() {
    assert_eq!(69.0, hz_to_midi(detect(&sine(440.0)).0).round());
}

#[test]
fn read_latest_returns_most_recent_samples_across_wrap() {
    let ring = SampleRing::new(8);
    ring.write(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    ring.write(&[7.0, 8.0, 9.0, 10.0]);
    let mut latest = [0f32; 5];
    assert!(ring.read_latest(&mut latest));
    assert_eq!([6.0, 7.0, 8.0, 9.0, 10.0], latest);
}

#[test]
fn read_latest_false_until_enough_data() {
    let ring = SampleRing::new(8);
    ring.write(&[1.0, 2.0]);
    assert!(!ring.read_latest(&mut [0.0; 4]));
}

#[test]
fn read_from_streams_in_order_and_snaps_forward_when_behind() {
    let ring = SampleRing::new(8);
    ring.write(&[1.0, 2.0, 3.0, 4.0]);
    let mut read = [0f32; 4];
    assert_eq!(4, ring.read_from(0, &mut read));
    assert_eq!([1.0, 2.0, 3.0, 4.0], read);
    assert_eq!(0, ring.read_from(4, &mut read));

    // 10 more: the oldest one kept has index 6.
    ring.write(&[5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0]);
    assert_eq!(4, ring.read_from(0, &mut read));
    assert_eq!([7.0, 8.0, 9.0, 10.0], read);
}

/// Regression in DJ: the monitor asked for index -512 right after the mics opened.
#[test]
fn read_from_negative_start_reads_from_the_beginning() {
    let ring = SampleRing::new(8);
    ring.write(&[1.0, 2.0, 3.0]);
    let mut read = [0f32; 4];
    assert_eq!(3, ring.read_from(-512, &mut read));
    assert_eq!([1.0, 2.0, 3.0], read[..3]);
}

/// Feeds one window of `block` and lets the median fill up.
fn note_after(mut pipeline: MicPipeline, block: &[f32]) -> f64 {
    process(pipeline.input(), block, 2);
    (0..5).for_each(|_| {
        pipeline.analyze();
    });
    pipeline.analyze().midi_note
}

#[test]
fn left_and_right_pipelines_see_only_their_channel() {
    let block = interleave(&tone(220.0, RATE, ANALYSIS_WINDOW, 0.3), &tone(440.0, RATE, ANALYSIS_WINDOW, 0.3));
    assert_eq!(57.0, note_after(pipeline(1, Left, RATE), &block)); // A3
    assert_eq!(69.0, note_after(pipeline(2, Right, RATE), &block)); // A4
}

#[test]
fn gate_below_threshold_produces_silence_and_no_pitch() {
    let quiet = tone(220.0, RATE, ANALYSIS_WINDOW, 0.005);
    let pipeline = MicPipeline::new(1, Left, RATE);
    pipeline.input().set_threshold(0.01);
    let input = pipeline.input().clone();
    assert_eq!(-1.0, note_after(pipeline, &interleave(&quiet, &quiet)));
    assert!(input.level_rms() > 0.0, "the meter still shows the level before the gate");
    assert!(input.is_gated());
}

#[test]
fn input_gain_lifts_quiet_signal_above_gate() {
    let quiet = tone(220.0, RATE, ANALYSIS_WINDOW, 0.005);
    let pipeline = MicPipeline::new(1, Left, RATE);
    pipeline.input().set_threshold(0.01);
    pipeline.input().set_input_gain(8.0);
    assert_eq!(57.0, note_after(pipeline, &interleave(&quiet, &quiet)));
}

/// How long the pitch analysis needs to report a new note: silence, then A4 from a known sample, analysis at the game's
/// 30 Hz, time until the smoothed note says A4. Calibration detects its tone through this same path.
#[test]
fn tone_onset_is_reported_after_the_analysis_delay() {
    const BLOCK: usize = 480; // 10 ms callbacks
    const ANALYZE_EVERY: usize = 1584; // 33 ms at 48 kHz
    const TONE_START: usize = 48000;
    let mut pipeline = pipeline(1, Mono, RATE);
    let (mut sample, mut next_analysis) = (0, ANALYZE_EVERY);
    let reported_at = 'reported: loop {
        assert!(sample < 3 * TONE_START, "never reported");
        let block: Vec<f32> = (sample..sample + BLOCK)
            .flat_map(|n| {
                let v = if n < TONE_START { 0.0 } else { 0.5 * (std::f64::consts::TAU * 440.0 * n as f64 / RATE).sin() };
                [v as f32; 2]
            })
            .collect();
        process(pipeline.input(), &block, 2);
        sample += BLOCK;
        while sample >= next_analysis {
            if (pipeline.analyze().midi_note - 69.0).abs() < 0.5 {
                break 'reported sample;
            }
            next_analysis += ANALYZE_EVERY;
        }
    };
    let delay_ms = (reported_at - TONE_START) as f64 / RATE * 1000.0;
    // DJ accepts 40–160; its comment says 60 at 48 kHz, and so it is here.
    assert_eq!(60.0, delay_ms);
}

#[test]
fn the_peak_is_the_loudest_since_it_was_last_read() {
    let mic = pipeline(1, Mono, RATE);
    let input = mic.input();
    input.set_input_gain(2.0);
    process(input, &[0.1, -0.6, 0.2], 1);
    process(input, &[0.3], 1);
    assert!((input.take_peak() - 1.2).abs() < 1e-6);
    assert_eq!(0.0, input.take_peak());
}
