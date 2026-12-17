//! A voice that sings a chart, for tests and the example.

use std::f64::consts::TAU;

use uk_core::songs::NoteTrack;
use uk_core::timing::beat_math;

/// Sings every note `cents_off`, from the start of the song. Between the notes it is quiet.
pub fn sing(track: &NoteTrack, bpm: f64, gap_ms: f64, rate: u32, seconds: f64, cents_off: f64) -> Vec<f32> {
    let mut samples = vec![0f32; (seconds * f64::from(rate)) as usize];
    for note in track.lines.iter().flat_map(|line| &line.notes) {
        let at = |beat: i32| beat_math::seconds_at(f64::from(beat), bpm, gap_ms);
        let (start_sec, end_sec) = (at(note.start_beat), at(note.start_beat + note.length_beats));
        // In an octave somebody can sing: the game does not mind which.
        let midi = f64::from(note.us_pitch.rem_euclid(12) + 60) + cents_off / 100.0;
        let hz = 440.0 * ((midi - 69.0) / 12.0).exp2();
        let first = (start_sec * f64::from(rate)).max(0.0) as usize;
        let last = ((end_sec * f64::from(rate)).max(0.0) as usize).min(samples.len());
        for (i, sample) in samples[first.min(last)..last].iter_mut().enumerate() {
            let t = i as f64 / f64::from(rate);
            let fade = (t / 0.01).min((last - first - i) as f64 / f64::from(rate) / 0.01).min(1.0);
            let voice: f64 = [0.5, 0.3, 0.2].iter().zip(1..).map(|(a, h)| a * (TAU * hz * f64::from(h) * t).sin()).sum();
            *sample = (0.3 * fade * voice) as f32;
        }
    }
    samples
}
