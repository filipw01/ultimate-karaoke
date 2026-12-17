use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::OutputCallback;
use crate::clock::now_us;

const CLICK_HZ: f64 = 2000.0;
const CLICK_SEC: f64 = 0.015;

/// Test sync: a short click every period on an output, exact to the sample.
pub struct SyncClicks {
    rate: f64,
    /// Samples from click to click.
    period: u64,
    click_length: u64,
    now_us: Box<dyn FnMut() -> f64 + Send>,
    written: u64,
    first_click: FirstClick,
}

/// When the first click was handed to the driver, so a screen can flash at every click plus the output latency setting:
/// the point in the chain libmpv's clock reports for the song.
#[derive(Clone)]
pub struct FirstClick(Arc<AtomicU64>);

impl FirstClick {
    /// On the core's clock; `None` before the first callback.
    pub fn at_us(&self) -> Option<f64> {
        let at = f64::from_bits(self.0.load(Relaxed));
        at.is_finite().then_some(at)
    }
}

impl SyncClicks {
    /// For an output that runs at `sample_rate_hz`. The game's period is
    /// [`SYNC_PERIOD_SEC`](uk_core::timing::latency_model::SYNC_PERIOD_SEC).
    pub fn new(sample_rate_hz: f64, period_sec: f64) -> Self {
        Self::with_clock(sample_rate_hz, period_sec, now_us)
    }

    /// With a clock of the test's.
    pub fn with_clock(sample_rate_hz: f64, period_sec: f64, now_us: impl FnMut() -> f64 + Send + 'static) -> Self {
        Self {
            rate: sample_rate_hz,
            period: (sample_rate_hz * period_sec).round() as u64,
            click_length: (sample_rate_hz * CLICK_SEC) as u64,
            now_us: Box::new(now_us),
            written: 0,
            first_click: FirstClick(Arc::new(AtomicU64::new(f64::INFINITY.to_bits()))),
        }
    }

    pub fn first_click(&self) -> FirstClick {
        self.first_click.clone()
    }

    pub fn into_callback(mut self) -> OutputCallback {
        Box::new(move |interleaved, frames, channels, _| self.on_output(interleaved, frames, channels))
    }

    /// Audio thread: adds the clicks.
    pub fn on_output(&mut self, interleaved: &mut [f32], frames: usize, channels: usize) {
        // Callbacks come early while the driver's buffer fills, and late when the thread is woken late. "Now − samples
        // written" is most exact where it is earliest, so the minimum is kept.
        let candidate = (self.now_us)() - self.written as f64 * 1e6 / self.rate;
        if candidate < f64::from_bits(self.first_click.0.load(Relaxed)) {
            self.first_click.0.store(candidate.to_bits(), Relaxed);
        }

        for (n, frame) in (self.written..).zip(interleaved.chunks_exact_mut(channels).take(frames)) {
            let in_period = n % self.period;
            if in_period < self.click_length {
                // A decaying 2 kHz burst: a sharp onset that survives small speakers.
                let envelope = (-(in_period as f64) / (self.click_length as f64 / 5.0)).exp() as f32;
                let click = 0.7 * envelope * (TAU * CLICK_HZ * in_period as f64 / self.rate).sin() as f32;
                frame.iter_mut().take(2).for_each(|s| *s += click);
            }
        }
        self.written += frames as u64;
    }
}
