use serde::{Deserialize, Serialize};

/// The dB range a level meter shows, set per meter (a song sits near 0 dBFS, a mic far lower). Linear in dB: `min_db` is
/// the left end, `max_db` the right; segments turn yellow from `warn_db` and red from `clip_db`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeterScale {
    pub min_db: f64,
    pub max_db: f64,
    pub warn_db: f64,
    pub clip_db: f64,
}

impl MeterScale {
    /// Music after the fader: RMS of a loud master is around −10 dBFS. Yellow at 80 %, red at 90 % of the range, as on
    /// every meter.
    pub const MUSIC: Self = Self::new(-40.0, 0.0, -8.0, -4.0);

    pub const fn new(min_db: f64, max_db: f64, warn_db: f64, clip_db: f64) -> Self {
        Self { min_db, max_db, warn_db, clip_db }
    }

    /// Linear amplitude (RMS, 1 = full scale) → 0..1 along the meter.
    pub fn fraction(&self, amplitude: f64) -> f64 {
        if amplitude <= 0.0 { 0.0 } else { self.fraction_of_db(20.0 * amplitude.log10()) }
    }

    /// dB → 0..1 along the meter, clamped.
    pub fn fraction_of_db(&self, db: f64) -> f64 {
        if self.max_db <= self.min_db { 0.0 } else { ((db - self.min_db) / (self.max_db - self.min_db)).clamp(0.0, 1.0) }
    }

    pub fn warn_fraction(&self) -> f64 {
        self.fraction_of_db(self.warn_db)
    }

    pub fn clip_fraction(&self) -> f64 {
        self.fraction_of_db(self.clip_db)
    }
}

/// Amplitude of a volume setting (0..1). mpv's software volume is cubic: 50 % is −18 dB, not −6 dB.
pub fn mpv_amplitude(volume: f64) -> f64 {
    if volume <= 0.0 { 0.0 } else { volume.powi(3) }
}
