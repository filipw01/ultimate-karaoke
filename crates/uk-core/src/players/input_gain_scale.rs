//! The mic gain knob works in dB (stored as a linear factor in [`PlayerConfig::input_gain`](super::PlayerConfig)). USB
//! singing mics differ by 20–30 dB (SingStar / Let's Sing need about 0.1×, others several ×), so a linear 0–10× knob
//! left the useful range in its first few percent.

/// 0.01×
pub const MIN_DB: f64 = -40.0;
/// 10×
pub const MAX_DB: f64 = 20.0;

pub fn to_db(gain: f64) -> f64 {
    if gain <= 0.0 { MIN_DB } else { (20.0 * gain.log10()).clamp(MIN_DB, MAX_DB) }
}

pub fn to_gain(db: f64) -> f64 {
    10f64.powf(db.clamp(MIN_DB, MAX_DB) / 20.0)
}

/// Half-dB steps.
pub fn snap_db(db: f64) -> f64 {
    (db * 2.0).round() / 2.0
}
