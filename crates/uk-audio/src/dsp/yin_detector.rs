/// YIN pitch estimator (de Cheveigné and Kawahara 2002). The single-precision steps stay in single precision and in this
/// order: scores depend on the last bit. Allocates only when created; for a worker thread, not for a callback.
pub struct YinDetector {
    window_size: usize,
    sample_rate_hz: f64,
    threshold: f32,
    /// Shortest and longest period looked for, samples.
    tau_min: usize,
    tau_max: usize,
    difference: Vec<f32>,
    /// Cumulative mean normalised difference.
    normalised: Vec<f32>,
}

impl YinDetector {
    /// Covers bass voices.
    pub const MIN_HZ: f64 = 60.0;
    /// Covers soprano and harmonics.
    pub const MAX_HZ: f64 = 1200.0;
    const THRESHOLD: f32 = 0.15;

    pub fn new(window_size: usize, sample_rate_hz: f64) -> Self {
        let tau_max = (window_size / 2).min((sample_rate_hz / Self::MIN_HZ) as usize);
        Self {
            window_size,
            sample_rate_hz,
            threshold: Self::THRESHOLD,
            tau_min: 2.max((sample_rate_hz / Self::MAX_HZ) as usize),
            tau_max,
            difference: vec![0.0; tau_max + 1],
            normalised: vec![0.0; tau_max + 1],
        }
    }

    /// `(frequency in Hz, clarity 0..1)`. The frequency is 0 when nothing repeats.
    pub fn detect(&mut self, window: &[f32]) -> (f64, f64) {
        if window.len() < self.window_size {
            return (0.0, 0.0);
        }

        let half = self.window_size / 2;
        for (tau, difference) in self.difference.iter_mut().enumerate() {
            let mut sum = 0f32;
            for (a, b) in window[..half].iter().zip(&window[tau..tau + half]) {
                let d = a - b;
                sum += d * d;
            }
            *difference = sum;
        }

        self.normalised[0] = 1.0;
        let mut running = 0f32;
        for tau in 1..=self.tau_max {
            running += self.difference[tau];
            self.normalised[tau] = if running == 0.0 { 1.0 } else { self.difference[tau] * tau as f32 / running };
        }

        let Some(best) = self.best_period() else { return (0.0, 0.0) };
        let clarity = f64::from((1.0 - self.normalised[best]).clamp(0.0, 1.0));
        (self.sample_rate_hz / self.refine(best), clarity)
    }

    /// The first dip below the threshold, walked down to its lowest point. Without one the lowest point of all: its
    /// clarity is low, so callers can reject it.
    fn best_period(&self) -> Option<usize> {
        let n = &self.normalised[..=self.tau_max];
        if let Some(mut tau) = (self.tau_min..n.len()).find(|&tau| n[tau] < self.threshold) {
            while tau + 1 < n.len() && n[tau + 1] < n[tau] {
                tau += 1;
            }
            return Some(tau);
        }

        let mut best = None;
        let mut lowest = f32::MAX;
        for (tau, value) in n.iter().enumerate().skip(self.tau_min) {
            if *value < lowest {
                (lowest, best) = (*value, Some(tau));
            }
        }
        best
    }

    /// A parabola through the lowest point and its neighbours: periods between samples.
    fn refine(&self, best: usize) -> f64 {
        if best > 0 && best < self.tau_max {
            let [before, at, after] = [best - 1, best, best + 1].map(|tau| self.normalised[tau]);
            let denominator = 2.0 * (2.0 * at - after - before);
            if denominator.abs() > 1e-12 {
                return f64::from(best as f32 + (after - before) / denominator);
            }
        }
        best as f64
    }
}
