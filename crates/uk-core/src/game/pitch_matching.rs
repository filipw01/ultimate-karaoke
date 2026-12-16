//! Pitch scales: MIDI (A4 = 69, C4 = 60) is what detectors produce; UltraStar pitch has C4 = 0. Matching is
//! octave-invariant — a singer an octave off still scores.

pub const MIDI_C4: f64 = 60.0;

pub fn hz_to_midi(hz: f64) -> f64 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

pub fn midi_to_us_pitch(midi: f64) -> f64 {
    midi - MIDI_C4
}

/// Semitone distance folded into [0, 6] (ignores the octave).
pub fn octave_distance(sung_midi: f64, target_us_pitch: i32) -> f64 {
    let semitones = (midi_to_us_pitch(sung_midi) - f64::from(target_us_pitch)).abs() % 12.0;
    if semitones > 6.0 { 12.0 - semitones } else { semitones }
}

/// Never with silence (a negative note).
pub fn matches(sung_midi: f64, target_us_pitch: i32, tolerance_semitones: f64) -> bool {
    sung_midi >= 0.0 && octave_distance(sung_midi, target_us_pitch) <= tolerance_semitones
}

/// Shifts the sung pitch by whole octaves into ±6 semitones of the target (for drawing the wrong-row fill).
pub fn wrap_to_target_octave(sung_midi: f64, target_us_pitch: i32) -> f64 {
    let target = f64::from(target_us_pitch);
    let mut sung_us_pitch = midi_to_us_pitch(sung_midi);
    while sung_us_pitch > target + 6.0 {
        sung_us_pitch -= 12.0;
    }

    while sung_us_pitch < target - 6.0 {
        sung_us_pitch += 12.0;
    }

    sung_us_pitch
}
