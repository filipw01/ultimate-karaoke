//! UltraStar timing. `#BPM` is written as quarter-beats: real beats per minute are 4× the tag value. All functions
//! take the tag value (`song.bpm`) and do the ×4 internally.

pub fn beat_length_sec(bpm: f64) -> f64 {
    60.0 / (bpm * 4.0)
}

/// Beat position at a game time. Negative before `#GAP` — never clamp it.
pub fn beat_at(game_time_sec: f64, bpm: f64, gap_ms: f64) -> f64 {
    (game_time_sec - gap_ms / 1000.0) / beat_length_sec(bpm)
}

pub fn seconds_at(beat: f64, bpm: f64, gap_ms: f64) -> f64 {
    beat * beat_length_sec(bpm) + gap_ms / 1000.0
}

/// Milliseconds → beats, used to shift the scoring window by the mic delay.
pub fn ms_to_beats(bpm: f64, ms: f64) -> f64 {
    (ms / 1000.0) * (bpm / 60.0) * 4.0
}

pub fn beats_to_ms(bpm: f64, beats: f64) -> f64 {
    beats * beat_length_sec(bpm) * 1000.0
}
