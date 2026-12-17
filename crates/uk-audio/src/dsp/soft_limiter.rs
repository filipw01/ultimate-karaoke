/// Keeps a signal below [`CEILING`](Self::CEILING) without clipping it: follows the peaks (up at once, down slowly) and
/// turns the whole signal down, more the louder it gets. Below [`KNEE`](Self::KNEE) it changes nothing.
#[derive(Debug, Clone)]
pub struct SoftLimiter {
    release: f32,
    peak: f32,
}

impl SoftLimiter {
    pub const KNEE: f32 = 0.7;
    pub const CEILING: f32 = 0.9;
    const RELEASE_SEC: f64 = 0.15;

    pub fn new(sample_rate_hz: f64) -> Self {
        Self { release: (-1.0 / (Self::RELEASE_SEC * sample_rate_hz)).exp() as f32, peak: 0.0 }
    }

    pub fn process(&mut self, sample: f32) -> f32 {
        // A broken sample would stay in the peak for good.
        if !sample.is_finite() {
            return 0.0;
        }
        self.peak = sample.abs().max(self.peak * self.release);
        if self.peak <= Self::KNEE {
            return sample;
        }
        const ROOM: f32 = SoftLimiter::CEILING - SoftLimiter::KNEE;
        sample * ((Self::CEILING - ROOM * ((Self::KNEE - self.peak) / ROOM).exp()) / self.peak)
    }
}
