//! Port of `Dsp/YinDetector.cs` (YIN, de Cheveigné & Kawahara 2002). Single-precision steps stay single precision, in
//! the same order, so the results match the C# ones. Allocation-free after construction; for a worker thread.
pub struct YinDetector {
    window_size: usize,
    sample_rate_hz: f64,
    threshold: f32,
    tau_min: usize,
    tau_max: usize,
    diff: Vec<f32>,
    cmnd: Vec<f32>,
}

impl YinDetector {
    /// 60–1200 Hz, absolute threshold 0.15.
    pub fn new(window_size: usize, sample_rate_hz: f64) -> Self {
        Self::with(window_size, sample_rate_hz, 60.0, 1200.0, 0.15)
    }

    pub fn with(window_size: usize, sample_rate_hz: f64, min_hz: f64, max_hz: f64, threshold: f32) -> Self {
        let tau_max = (window_size / 2).min((sample_rate_hz / min_hz) as usize);
        YinDetector {
            window_size,
            sample_rate_hz,
            threshold,
            tau_min: 2.max((sample_rate_hz / max_hz) as usize),
            tau_max,
            diff: vec![0.0; tau_max + 1],
            cmnd: vec![0.0; tau_max + 1],
        }
    }

    /// (frequency in Hz, clarity 0..1); frequency 0 when no periodicity is found.
    pub fn detect(&mut self, window: &[f32]) -> (f64, f64) {
        if window.len() < self.window_size {
            return (0.0, 0.0);
        }
        let half = self.window_size / 2;

        // Difference function over the first half of the window.
        for tau in 0..=self.tau_max {
            let mut sum = 0f32;
            for (a, b) in window[..half].iter().zip(&window[tau..tau + half]) {
                let d = a - b;
                sum += d * d;
            }
            self.diff[tau] = sum;
        }

        // Cumulative mean normalised difference.
        self.cmnd[0] = 1.0;
        let mut running = 0f32;
        for tau in 1..=self.tau_max {
            running += self.diff[tau];
            self.cmnd[tau] = if running == 0.0 { 1.0 } else { self.diff[tau] * tau as f32 / running };
        }

        // First dip under the threshold, walked down to its minimum; else the global minimum with its low clarity.
        let c = &self.cmnd;
        let mut best = None;
        let mut tau = self.tau_min;
        while tau <= self.tau_max {
            if c[tau] < self.threshold {
                while tau + 1 <= self.tau_max && c[tau + 1] < c[tau] {
                    tau += 1;
                }
                best = Some(tau);
                break;
            }
            tau += 1;
        }
        let best = match best {
            Some(b) => b,
            None => {
                let mut min = f32::MAX;
                let mut b = None;
                for tau in self.tau_min..=self.tau_max {
                    if c[tau] < min {
                        min = c[tau];
                        b = Some(tau);
                    }
                }
                match b {
                    Some(b) => b,
                    None => return (0.0, 0.0),
                }
            }
        };

        // Parabolic interpolation for sub-sample accuracy.
        let mut refined = best as f64;
        if best > 0 && best < self.tau_max {
            let (s0, s1, s2) = (c[best - 1], c[best], c[best + 1]);
            let denom = 2.0 * (2.0 * s1 - s2 - s0);
            if denom.abs() > 1e-12 {
                refined = (best as f32 + (s2 - s0) / denom) as f64;
            }
        }
        (self.sample_rate_hz / refined, (1.0 - c[best]).clamp(0.0, 1.0) as f64)
    }
}
