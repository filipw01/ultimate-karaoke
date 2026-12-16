//! The pitch path over recorded samples, in sample time: no clock, so every run must give the same result.
use crate::pipeline::{ChannelSide, MicPipeline, PitchSample};
use std::f64::consts::TAU;

/// Blocks of `block` frames, an analysis every 33 ms of audio.
pub fn pitch_sequence(mono: &[f32], rate: f64, block: usize) -> Vec<PitchSample> {
    let analyze_every = (rate * 0.033).round() as usize;
    let mut p = MicPipeline::new(1, ChannelSide::Mono, rate);
    let mut scratch = vec![0f32; block];
    let (mut done, mut next, mut out) = (0, analyze_every, vec![]);
    for b in mono.chunks(block) {
        p.input().process(b, b.len(), 1, &mut scratch);
        done += b.len();
        while done >= next {
            out.push(p.analyze());
            next += analyze_every;
        }
    }
    out
}

/// Sung-like notes: harmonics, vibrato, breath noise and rests between notes.
pub fn synthetic_singer(rate: f64, seconds: f64) -> Vec<f32> {
    let notes = [57.0, 60.0, 64.0, 62.0, 69.0, 67.0, 48.0, 72.0, 55.0, 59.0];
    let mut rng = 0x2545F4914F6CDD1Du64;
    let mut phase = 0.0;
    (0..(rate * seconds) as usize)
        .map(|i| {
            let t = i as f64 / rate;
            let (k, u) = ((t / 0.5) as usize, t % 0.5);
            let midi = notes[k % notes.len()] + 0.3 * (TAU * 5.5 * t).sin();
            phase = (phase + 440.0 * ((midi - 69.0) / 12.0f64).exp2() / rate) % 1.0;
            let env = if u < 0.4 { (u / 0.02).min(1.0) * ((0.4 - u) / 0.03).min(1.0) } else { 0.0 };
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let noise = (rng >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
            let voice: f64 = [0.5, 0.35, 0.25, 0.15, 0.08].iter().enumerate().map(|(h, a)| a * (TAU * phase * (h + 1) as f64).sin()).sum();
            (0.25 * env * voice + 0.003 * noise) as f32
        })
        .collect()
}
