//! Which song position is heard when. The audio callback publishes one fact per block (this position leaves the
//! converter at this time); any thread reads it without a lock.
use std::sync::atomic::{AtomicU64, Ordering::{Acquire, Relaxed, Release}, fence};
use std::time::Instant;

/// From `at_us` on, the song is at `position_sec` and moves at `speed`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    /// Microseconds on the core's clock. Usually a little in the future: the block is still in the driver's buffer.
    pub at_us: f64,
    pub position_sec: f64,
    /// 0 = paused or scrubbing.
    pub speed: f64,
    /// The loop's start and end in seconds; end 0 = none.
    pub loop_start_sec: f64,
    pub loop_end_sec: f64,
    /// Counts seeks, pauses, speed and loop changes: a new number means "do not expect it to continue the last one".
    pub jump: f64,
    /// When that jump is heard. Blocks can come in pairs, so a reader may never see the block that jumped.
    pub jump_at_us: f64,
}

impl Heard {
    pub fn position_at(&self, us: f64) -> f64 {
        let p = self.position_sec + (us - self.at_us) / 1e6 * self.speed;
        if self.loop_end_sec > 0.0 && p >= self.loop_end_sec { self.loop_start_sec + (p - self.loop_end_sec) % (self.loop_end_sec - self.loop_start_sec) } else { p }
    }
}

/// A sequence lock over the seven numbers.
#[derive(Default)]
pub struct Published {
    sequence: AtomicU64,
    values: [AtomicU64; 7],
}

impl Published {
    /// One writer: the audio callback.
    pub fn set(&self, h: Heard) {
        let s = self.sequence.load(Relaxed);
        self.sequence.store(s + 1, Relaxed);
        fence(Release);
        for (a, v) in self.values.iter().zip([h.at_us, h.position_sec, h.speed, h.loop_start_sec, h.loop_end_sec, h.jump, h.jump_at_us]) {
            a.store(v.to_bits(), Relaxed);
        }
        self.sequence.store(s + 2, Release);
    }

    pub fn get(&self) -> Heard {
        loop {
            let s = self.sequence.load(Acquire);
            let v = [0, 1, 2, 3, 4, 5, 6].map(|i| f64::from_bits(self.values[i].load(Relaxed)));
            fence(Acquire);
            if s % 2 == 0 && self.sequence.load(Relaxed) == s {
                return Heard { at_us: v[0], position_sec: v[1], speed: v[2], loop_start_sec: v[3], loop_end_sec: v[4], jump: v[5], jump_at_us: v[6] };
            }
            std::hint::spin_loop();
        }
    }
}

/// The core's clock: microseconds since the first use.
pub fn now_us() -> f64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as f64 / 1e3
}

/// Smooths the times the driver reports (they jitter by milliseconds) with a delay-locked loop, as JACK does.
pub struct Smoother {
    /// Expected time of the next block, microseconds per frame.
    next: f64,
    per_frame: f64,
    nominal: f64,
    pub resets: u64,
}

impl Smoother {
    pub fn new(rate: f64) -> Self {
        Smoother { next: 0.0, per_frame: 1e6 / rate, nominal: 1e6 / rate, resets: 0 }
    }

    /// The smoothed time of this block's first frame.
    pub fn block(&mut self, measured_us: f64, frames: usize) -> f64 {
        const BANDWIDTH_HZ: f64 = 0.1;
        let error = measured_us - self.next;
        // First block, an underrun or a stall: start again from what the driver says.
        if error.abs() > 30_000.0 {
            self.next = measured_us;
            self.per_frame = self.nominal;
            self.resets += 1;
        }
        let error = measured_us - self.next;
        let omega = std::f64::consts::TAU * BANDWIDTH_HZ * frames as f64 * self.nominal / 1e6;
        let at = self.next + std::f64::consts::SQRT_2 * omega * error;
        self.per_frame = (self.per_frame + omega * omega * error / frames as f64).clamp(self.nominal * 0.999, self.nominal * 1.001);
        self.next = at + frames as f64 * self.per_frame;
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_a_drifting_jittery_clock() {
        let mut s = Smoother::new(48000.0);
        let mut x = 1u32;
        let mut worst = 0f64;
        for n in 0..6000 {
            // The device runs 80 ppm fast; its reports jitter by ±2 ms.
            let truth = 1e6 + n as f64 * 512.0 / 48000.0 * 1e6 * (1.0 - 80e-6);
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            let jitter = (x >> 16) as f64 / 65536.0 * 4000.0 - 2000.0;
            let at = s.block(truth + jitter, 512);
            if n > 1500 {
                worst = worst.max((at - truth).abs());
            }
        }
        assert!(worst < 400.0, "{worst} µs");
        assert_eq!(1, s.resets);
    }

    #[test]
    fn positions_wrap_in_the_loop() {
        let h = Heard { at_us: 1e6, position_sec: 9.0, speed: 0.5, loop_start_sec: 4.0, loop_end_sec: 10.0, ..Heard::default() };
        assert_eq!(9.5, h.position_at(2e6));
        assert_eq!(4.5, h.position_at(4e6));
    }
}
