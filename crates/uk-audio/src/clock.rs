//! The core's clock, which every time in this crate is on.

use std::sync::OnceLock;
use std::time::Instant;

/// Microseconds since the first call. Only goes forward.
pub fn now_us() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as f64 / 1e3
}
