//! The speed round: the song's playing span ([`SongTimeline`]) in [`RAMP_COUNT`] equal ramps. Each rises from
//! [`START_SPEED`] to [`PEAK_SPEED`] on a cubic ease-in — slowly at first, faster towards its end — and then drops back to
//! [`START_SPEED`] for the next. Before each drop the singers see 3-2-1 in real seconds; the last ramp ends with the song,
//! without a countdown. Pure functions of the song position, so after a jump (skipping ahead) every value is right at once.

use super::SongTimeline;

/// Speed (× normal) at the start of the song and after every drop.
pub const START_SPEED: f64 = 0.75;

/// Speed (× normal) at the end of every ramp, just before the drop.
pub const PEAK_SPEED: f64 = 1.5;

/// Ramps across the song.
pub const RAMP_COUNT: i32 = 3;

/// Real seconds the countdown before a drop takes: 3, 2, 1.
pub const WARNING_SEC: i32 = 3;

/// Cubic: the first half of a ramp gains an eighth of the rise (0.75× → 0.84×), the last fifth almost half of it (1.13× →
/// 1.5×) — clearly accelerating. 2 would be the gentler quadratic.
const EASE_EXPONENT: i32 = 3;

/// Simpson's rule over the rest of a ramp: the curve is smooth, a 100 s ramp comes out within 1 µs.
const INTEGRATION_STEPS: i32 = 64;

/// Playback speed (× normal) at a game time; outside the span it clamps.
pub fn speed_at(timeline: SongTimeline, game_time_sec: f64) -> f64 {
    speed_in_ramp(locate(timeline, game_time_sec).1)
}

/// The ramp playing at a game time: 0 to [`RAMP_COUNT`] − 1.
pub fn ramp_at(timeline: SongTimeline, game_time_sec: f64) -> i32 {
    locate(timeline, game_time_sec).0
}

/// Real seconds until the speed drops back to [`START_SPEED`], as the singers live them: the song runs at the ramp's
/// rising speed meanwhile, so near the peak 4.5 s of song pass in about 3 s. `None` in the last ramp (the song ends at its
/// peak) and for a span without length.
pub fn seconds_to_drop(timeline: SongTimeline, game_time_sec: f64) -> Option<f64> {
    let (ramp, fraction) = locate(timeline, game_time_sec);
    let length_sec = timeline.length_sec();
    (length_sec > 0.0 && ramp < RAMP_COUNT - 1).then(|| length_sec / f64::from(RAMP_COUNT) * real_sec_per_ramp_sec(fraction))
}

/// The countdown the singers see at a game time: 3, 2, 1 in the last [`WARNING_SEC`] real seconds before a drop, each for
/// one second; 0 otherwise.
pub fn warning_at(timeline: SongTimeline, game_time_sec: f64) -> i32 {
    match seconds_to_drop(timeline, game_time_sec) {
        Some(sec) if sec > 0.0 && sec <= f64::from(WARNING_SEC) => sec.ceil() as i32,
        _ => 0,
    }
}

/// The ramp, and how far through it (0–1).
fn locate(timeline: SongTimeline, game_time_sec: f64) -> (i32, f64) {
    let length_sec = timeline.length_sec();
    if length_sec <= 0.0 {
        return (0, 0.0);
    }

    // Multiplied before dividing: a third of the span gives exactly 1, not 0.999… (the drop lands on the boundary).
    let ramps = timeline.elapsed_sec(game_time_sec) * f64::from(RAMP_COUNT) / length_sec;
    let ramp = (ramps as i32).min(RAMP_COUNT - 1);
    (ramp, ramps - f64::from(ramp))
}

fn speed_in_ramp(fraction: f64) -> f64 {
    START_SPEED + (PEAK_SPEED - START_SPEED) * fraction.powi(EASE_EXPONENT)
}

/// Real seconds per second of the ramp's song time from `fraction` to its end: ∫ dp / speed(p).
fn real_sec_per_ramp_sec(fraction: f64) -> f64 {
    let step = (1.0 - fraction) / f64::from(INTEGRATION_STEPS);
    let inner: f64 =
        (1..INTEGRATION_STEPS).map(|i| if i % 2 == 1 { 4.0 } else { 2.0 } / speed_in_ramp(fraction + f64::from(i) * step)).sum();
    (1.0 / speed_in_ramp(fraction) + inner + 1.0 / speed_in_ramp(1.0)) * step / 3.0
}
