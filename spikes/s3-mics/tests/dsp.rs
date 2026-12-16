//! Port of `tests/UltrastarDJ.Audio.Tests/DspTests.cs` and the `PitchRingBuffer` tests of `UltrastarDJ.Core.Tests`.
use s3_mics::pipeline::{ChannelSide, MicPipeline, WINDOW_SIZE};
use s3_mics::pitch::{PitchRingBuffer, hz_to_midi};
use s3_mics::ring::SampleRing;
use s3_mics::yin::YinDetector;
use std::f64::consts::TAU;

const RATE: f64 = 48000.0;

fn sine(hz: f64, n: usize, amp: f64) -> Vec<f32> {
    (0..n).map(|i| (amp * (TAU * hz * i as f64 / RATE).sin()) as f32).collect()
}

fn interleave(left: &[f32], right: &[f32]) -> Vec<f32> {
    left.iter().zip(right).flat_map(|(l, r)| [*l, *r]).collect()
}

// ── YinDetectorTests ──

#[test]
fn detect_pure_sine_within_third_of_a_semitone() {
    for hz in [82.41, 130.81, 261.63, 440.0, 659.25, 1046.5] {
        let mut yin = YinDetector::new(WINDOW_SIZE, RATE);
        let (f, clarity) = yin.detect(&sine(hz, WINDOW_SIZE, 0.5));
        let cents = 1200.0 * (f / hz).log2();
        assert!((-33.0..=33.0).contains(&cents), "{hz} Hz: {cents} cents");
        assert!(clarity > 0.9, "{hz} Hz: clarity {clarity}");
    }
}

#[test]
fn detect_voice_like_harmonics_finds_fundamental_not_harmonic() {
    let n = WINDOW_SIZE;
    let mut s = vec![0f32; n];
    for (h, a) in [(1.0, 0.5), (2.0, 0.35), (3.0, 0.25), (4.0, 0.15)] {
        for (d, v) in s.iter_mut().zip(sine(220.0 * h, n, a)) {
            *d += v;
        }
    }
    let (f, _) = YinDetector::new(n, RATE).detect(&s);
    assert!((215.0..=225.0).contains(&f), "{f}");
}

#[test]
fn detect_silence_returns_no_pitch() {
    let (f, clarity) = YinDetector::new(WINDOW_SIZE, RATE).detect(&vec![0.0; WINDOW_SIZE]);
    assert!(f == 0.0 || clarity < 0.5, "silence produced f={f} clarity={clarity}");
}

#[test]
fn detect_white_noise_low_clarity() {
    let mut x = 42u64;
    let s: Vec<f32> = (0..WINDOW_SIZE)
        .map(|_| {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((x >> 33) as f32 / (1u64 << 31) as f32 * 2.0 - 1.0) * 0.5
        })
        .collect();
    let (_, clarity) = YinDetector::new(s.len(), RATE).detect(&s);
    assert!(clarity < 0.9, "noise clarity {clarity}");
}

#[test]
fn hz_to_midi_round_trips_with_detector() {
    let (f, _) = YinDetector::new(WINDOW_SIZE, RATE).detect(&sine(440.0, WINDOW_SIZE, 0.5));
    assert_eq!(69.0, hz_to_midi(f).round_ties_even());
}

// ── SampleRingTests ──

#[test]
fn read_latest_returns_most_recent_samples_across_wrap() {
    let ring = SampleRing::new(8);
    ring.write(&[1., 2., 3., 4., 5., 6.]);
    ring.write(&[7., 8., 9., 10.]);
    let mut dst = [0f32; 5];
    assert!(ring.read_latest(&mut dst));
    assert_eq!([6., 7., 8., 9., 10.], dst);
}

#[test]
fn read_latest_false_until_enough_data() {
    let ring = SampleRing::new(8);
    ring.write(&[1., 2.]);
    assert!(!ring.read_latest(&mut [0f32; 4]));
}

#[test]
fn read_from_streams_in_order_and_snaps_forward_when_behind() {
    let ring = SampleRing::new(8);
    ring.write(&[1., 2., 3., 4.]);
    let mut dst = [0f32; 4];
    assert_eq!(4, ring.read_from(0, &mut dst));
    assert_eq!([1., 2., 3., 4.], dst);
    assert_eq!(0, ring.read_from(4, &mut dst));

    ring.write(&[5., 6., 7., 8., 9., 10., 11., 12., 13., 14.]);
    assert_eq!(4, ring.read_from(0, &mut dst));
    assert_eq!([7., 8., 9., 10.], dst);
}

#[test]
fn read_from_negative_start_reads_from_the_beginning() {
    let ring = SampleRing::new(8);
    ring.write(&[1., 2., 3.]);
    let mut dst = [0f32; 4];
    assert_eq!(3, ring.read_from(-512, &mut dst));
    assert_eq!([1., 2., 3.], dst[..3]);
}

// ── MicPipelineTests ──

#[test]
fn left_and_right_pipelines_see_only_their_channel() {
    let n = WINDOW_SIZE;
    let block = interleave(&sine(220.0, n, 0.3), &sine(440.0, n, 0.3));
    let mut left = MicPipeline::new(1, ChannelSide::Left, RATE);
    let mut right = MicPipeline::new(2, ChannelSide::Right, RATE);
    left.input().set_threshold(0.0);
    right.input().set_threshold(0.0);
    let mut scratch = vec![0f32; n];
    left.input().process(&block, n, 2, &mut scratch);
    right.input().process(&block, n, 2, &mut scratch);
    for _ in 0..5 {
        left.analyze();
        right.analyze();
    }
    assert_eq!(57.0, left.analyze().midi_note);
    assert_eq!(69.0, right.analyze().midi_note);
}

#[test]
fn gate_below_threshold_produces_silence_and_no_pitch() {
    let n = WINDOW_SIZE;
    let tone = sine(220.0, n, 0.005);
    let mut p = MicPipeline::new(1, ChannelSide::Left, RATE);
    p.input().set_threshold(0.01);
    p.input().process(&interleave(&tone, &tone), n, 2, &mut vec![0f32; n]);
    for _ in 0..5 {
        p.analyze();
    }
    assert_eq!(-1.0, p.analyze().midi_note);
    assert!(p.input().level_rms() > 0.0, "meter still shows pre-gate level");
    assert!(p.input().is_gated());
}

#[test]
fn input_gain_lifts_quiet_signal_above_gate() {
    let n = WINDOW_SIZE;
    let tone = sine(220.0, n, 0.005);
    let mut p = MicPipeline::new(1, ChannelSide::Left, RATE);
    p.input().set_threshold(0.01);
    p.input().set_input_gain(8.0);
    p.input().process(&interleave(&tone, &tone), n, 2, &mut vec![0f32; n]);
    for _ in 0..5 {
        p.analyze();
    }
    assert_eq!(57.0, p.analyze().midi_note);
}

// ── PitchPathDelayTests ──

#[test]
fn tone_onset_is_reported_after_the_analysis_delay() {
    let delay_ms = s3_mics::latency::analysis_delay_ms(RATE, 480, 0, 440.0).expect("tone not recognised");
    // Window (≈ 43 ms) + up to one analysis period (33 ms) + the median. DJ measured 60 ms.
    assert!((40.0..=160.0).contains(&delay_ms), "{delay_ms}");
}

// ── PitchRingBufferTests, PitchMatching ──

#[test]
fn hz_to_midi_reference_values() {
    assert!((hz_to_midi(440.0) - 69.0).abs() < 1e-9);
    assert!((hz_to_midi(261.6256) - 60.0).abs() < 1e-3);
}

#[test]
fn median_rejects_single_spike() {
    let mut b = PitchRingBuffer::new();
    for v in [60., 60., 84., 60., 60.] {
        b.push(v);
    }
    assert_eq!(60.0, b.median());
}

#[test]
fn median_ignores_silence_samples() {
    let mut b = PitchRingBuffer::new();
    b.push(-1.0);
    b.push(62.0);
    b.push(-1.0);
    assert_eq!(62.0, b.median());
}

#[test]
fn median_empty_or_all_silent_is_minus_one_and_reset_clears() {
    let mut b = PitchRingBuffer::new();
    assert_eq!(-1.0, b.median());
    b.push(-1.0);
    assert_eq!(-1.0, b.median());
    b.push(60.0);
    b.reset();
    assert_eq!(-1.0, b.median());
}
