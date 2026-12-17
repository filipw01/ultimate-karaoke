use chrono::{DateTime, TimeDelta, Utc};

/// How many new YouTube lookups the phones' previews may cause: up to `burst` at once, then one more every `every`.
/// YouTube counts lookups and pauses after too many ("confirm you're not a bot"), and that pause would stop the Game
/// Player's YouTube songs too, so the guests' browsing gets only a small share.
#[derive(Debug, Clone)]
pub struct LookupAllowance {
    burst: f64,
    every: TimeDelta,
    available: f64,
    counted_at: Option<DateTime<Utc>>,
}

impl LookupAllowance {
    /// `burst`: allowed at once, after a quiet while. `every`: how long it takes to earn one more.
    pub fn new(burst: u32, every: TimeDelta) -> Self {
        Self { burst: burst.into(), every, available: burst.into(), counted_at: None }
    }

    /// Takes one lookup if one is left now.
    pub fn try_take(&mut self, now: DateTime<Utc>) -> bool {
        // A clock set back earns nothing (and takes nothing away).
        if self.counted_at.is_none_or(|counted| now > counted) {
            let passed = self.counted_at.map_or(TimeDelta::zero(), |counted| now - counted);
            self.available = self.burst.min(self.available + passed.as_seconds_f64() / self.every.as_seconds_f64());
            self.counted_at = Some(now);
        }

        if self.available < 1.0 {
            return false;
        }

        self.available -= 1.0;
        true
    }
}
