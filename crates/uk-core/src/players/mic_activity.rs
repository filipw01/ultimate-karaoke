//! How loud a player sings, for the beamer's little mic meter.

pub const RANGE_DB: f64 = 30.0;

/// 0 at or below the player's noise gate (room noise and the speakers don't move it), 1 at [`RANGE_DB`] above it.
/// Logarithmic like a mixer meter. Both arguments are linear amplitudes.
pub fn level(rms: f64, gate: f64) -> f64 {
    if rms <= 0.0 || rms <= gate {
        return 0.0;
    }

    let db_above_gate = 20.0 * (rms / gate.max(1e-6)).log10();
    (db_above_gate / RANGE_DB).clamp(0.0, 1.0)
}
