//! Makes `../sung.json`: what the app's own pitch detection hears in a made-up voice that sings along to the chart in there.
//! The editor's tests feed it to the page as the microphone's messages. From this folder:
//!
//! `CARGO_TARGET_DIR=../../local/voice-target cargo run --release > ../sung.json`

use std::f64::consts::TAU;

use uk_audio::mics::MicPipeline;
use uk_core::game::pitch_matching::hz_to_midi;
use uk_core::players::MicChannelSide;

const RATE: f64 = 48_000.0;
const WINDOW: f64 = 2048.0;
const SECONDS: f64 = 9.0;
/// Beat 0 is at 1000 ms, a beat lasts 50 ms. `~` in place of a space.
const CHART: [&str; 10] = [
    ": 0 12 60 right",
    ": 14 12 64 octave~",
    ": 28 12 62 sharp~",
    ": 42 12 67 flat~",
    ": 56 12 65 wrong~",
    "- 69",
    ": 70 16 60 vibrato~",
    ": 90 12 64 silent~",
    ": 104 16 62 slide~",
    ": 124 12 60 breathy~",
];

/// The pitch sung at a beat, and how much of the voice is breath.
fn sung(beat: f64) -> Option<(f64, f64)> {
    // A singer is a little late
    let beat = beat - 0.6;
    let within = |from: f64, to: f64| (from..to).contains(&beat);
    Some(match beat {
        _ if within(0.0, 12.0) => (60.1, 0.0),
        _ if within(14.0, 26.0) => (52.0, 0.0),
        _ if within(28.0, 40.0) => (63.0, 0.0),
        _ if within(42.0, 54.0) => (64.9, 0.0),
        _ if within(56.0, 68.0) => (60.0, 0.0),
        _ if within(70.0, 86.0) => (60.0 + 0.7 * (TAU * beat * 0.05 * 5.5).sin(), 0.0),
        _ if within(104.0, 120.0) => (58.0 + (beat - 104.0) / 16.0 * 8.0, 0.0),
        _ if within(124.0, 136.0) => (60.0, 1.0),
        _ => return None,
    })
}

fn main() {
    let mut pipeline = MicPipeline::new(1, MicChannelSide::Left, RATE);
    let mut scratch = [0.0; 480];
    let (mut phase, mut loudness, mut noise) = (0.0, 0.0, 1u32);
    let mut samples = Vec::new();
    let mut next = 0.0;
    for block in 0..(SECONDS * RATE) as usize / 480 {
        let voice: Vec<f32> = (0..480)
            .map(|i| {
                let ms = (block * 480 + i) as f64 / RATE * 1e3;
                let now = sung((ms - 1000.0) / 50.0);
                loudness += (if now.is_some() { 0.25 } else { 0.0 } - loudness) / 400.0;
                let (pitch, breath) = now.unwrap_or((60.0, 0.0));
                phase += 440.0 * 2f64.powf((pitch - 69.0) / 12.0) / RATE;
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let breeze = f64::from(noise) / f64::from(u32::MAX) - 0.5;
                let tone: f64 = (1..=6).map(|k| (TAU * phase * f64::from(k)).sin() / f64::from(k)).sum();
                (loudness * (tone * (1.0 - breath) + breeze * (0.01 + breath))) as f32
            })
            .collect();
        pipeline.input().process(&voice, voice.len(), 1, &mut scratch);
        let written = ((block + 1) * 480) as f64;
        if written < next {
            continue;
        }
        // 30 a second, as the app does
        next += RATE / 30.0;
        let sample = pipeline.analyze();
        let level = (pipeline.input().take_peak() * 3.0).min(1.0);
        let heard = |value: f64| if sample.midi_note < 0.0 { "null".into() } else { format!("{value}") };
        let raw = (hz_to_midi(sample.frequency_hz.max(1.0)) * 100.0).round() / 100.0;
        let ms = ((written - WINDOW / 2.0) / RATE * 1e3).round().max(0.0);
        samples.push(format!("    [{ms}, {}, {}, {:.2}]", heard(sample.midi_note), heard(raw), level));
    }
    let chart: Vec<_> = CHART.iter().map(|line| format!("    \"{}\"", line.replace('~', "_"))).collect();
    println!("{{\n  \"chart\": [\n{}\n  ],\n  \"samples\": [\n{}\n  ]\n}}", chart.join(",\n"), samples.join(",\n"));
}
