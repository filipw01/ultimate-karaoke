//! The MIX knob: how loud a mic is on the speaker, nothing else (gain, gate and scoring do not see it). Up to 100 % it is
//! linear over the first [`UNITY_KNOB`] of its travel; above, it makes the voice louder in dB, up to [`MAX_DB`] — as much
//! as a hot mic's input gain is usually turned down. Snaps to 100 %.

use super::{PlayerConfig, input_gain_scale};

pub const MAX_DB: f64 = 30.0;
/// The knob's place (0–1) at 100 %.
pub const UNITY_KNOB: f64 = 0.6;
/// The knob's place at a new player's mix, 80 %.
pub const DEFAULT_KNOB: f64 = PlayerConfig::DEFAULT_GAIN * UNITY_KNOB;
const SNAP_RANGE: f64 = 0.015;

/// [`MAX_DB`] as a factor, about 31.6.
pub fn max_gain() -> f64 {
    factor_of(MAX_DB)
}

/// The factor for a knob position: whole percent up to 100 %, half dB above.
pub fn to_gain(knob: f64) -> f64 {
    let knob = if knob.is_finite() { knob.clamp(0.0, 1.0) } else { DEFAULT_KNOB };
    if (knob - UNITY_KNOB).abs() <= SNAP_RANGE {
        1.0
    } else if knob < UNITY_KNOB {
        (knob / UNITY_KNOB * 100.0).round() / 100.0
    } else {
        factor_of(input_gain_scale::snap_db((knob - UNITY_KNOB) / (1.0 - UNITY_KNOB) * MAX_DB))
    }
}

pub fn to_knob(gain: f64) -> f64 {
    if gain <= 1.0 {
        gain.max(0.0) * UNITY_KNOB
    } else {
        (UNITY_KNOB + 20.0 * gain.log10() / MAX_DB * (1.0 - UNITY_KNOB)).min(1.0)
    }
}

/// The factor from the two saved parts. The part above 100 % is saved on its own: a level above 1 alone comes from an old
/// version (up to 2) and has long been played as 1 — it must not get louder now; and an older version that reads these
/// settings plays 100 %.
pub fn join(level: f64, boost: f64) -> f64 {
    if level < 1.0 { level.max(0.0) } else { boost.clamp(1.0, max_gain()) }
}

/// (level, boost), for [`join`].
pub fn split(gain: f64) -> (f64, f64) {
    if gain <= 1.0 { (gain.max(0.0), 1.0) } else { (1.0, (gain.min(max_gain()) * 10_000.0).round() / 10_000.0) }
}

fn factor_of(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}
