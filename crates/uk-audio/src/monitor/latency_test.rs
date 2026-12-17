use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::thread;
use std::time::{Duration, Instant};

use uk_core::localization::text;
use uk_core::players::MicBinding;

use crate::mics::{ANALYZE_PERIOD, MicPipeline, input_callback};
use crate::{AudioBackend, AudioError, OutputCallback, OutputOptions};

// A4: a clean, mid-range note every mic and the pitch detector handle well.
const TONE_HZ: f64 = 440.0;
const TONE_MIDI: f64 = 69.0;
const TONE_SEC: f64 = 0.5;
const SETTLE: Duration = Duration::from_millis(500);
const SILENCE_TIMEOUT: Duration = Duration::from_secs(1);
const TRIAL_TIMEOUT: Duration = Duration::from_millis(1500);
const GAP_BETWEEN_TRIALS: Duration = Duration::from_millis(700);
/// Output and analysis alone take longer than 30 ms; what takes over 1.2 s is not this tone.
const PLAUSIBLE_MS: std::ops::RangeInclusive<f64> = 30.0..=1200.0;

/// Measures a player's total latency the way the game uses it: an A4 on the game's output → speaker → air → mic → USB →
/// the game's own pitch analysis → the moment it says A4. The result has the output's latency in it; the game subtracts
/// that device's setting (`uk_core::timing::latency_model`).
#[derive(Debug, Clone, PartialEq)]
pub struct LatencyTest {
    /// Odd numbers give a clean median.
    pub trials: usize,
    /// The player's, so quiet mics are analysed as in the game.
    pub input_gain: f64,
    /// The tone's peak, 0–1.
    pub loudness: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyResult {
    pub trials_ms: Vec<f64>,
    pub median_ms: f64,
}

impl Default for LatencyTest {
    fn default() -> Self {
        Self { trials: 5, input_gain: 1.0, loudness: 0.8 }
    }
}

impl LatencyTest {
    /// Takes about two seconds per trial on the caller's thread. `progress` gets each trial's milliseconds.
    pub fn run(
        &self,
        backend: &dyn AudioBackend,
        output_device_id: &str,
        mic: &MicBinding,
        cancel: &AtomicBool,
        mut progress: impl FnMut(f64),
    ) -> Result<LatencyResult, AudioError> {
        let find =
            |id: &str, key, english| backend.find(id).ok_or_else(|| AudioError::Failed(text::format(key, english, &[id.into()])));
        let input = find(&mic.device_id, "calibration.mic_missing", "Mic device not found: {0}")?;
        let output = find(output_device_id, "calibration.output_missing", "Output device not found: {0}")?;

        // No gate: a quiet room must not hide the tone.
        let mut pipeline = MicPipeline::new(0, mic.channel, input.default_sample_rate_hz);
        pipeline.input().set_input_gain(self.input_gain);
        pipeline.input().set_threshold(0.0);
        let tone = Tone::new(output.default_sample_rate_hz, self.loudness);
        let _input = backend.open_input(&input.id, 2, input_callback(vec![pipeline.input().clone()]))?;
        let _output = backend.open_output(&output.id, OutputOptions::default(), tone.callback())?;
        let watch = Watch { cancel };
        watch.pause(SETTLE)?;

        let mut trials_ms = vec![];
        for trial in 1..=self.trials {
            pipeline.reset();
            watch.until(&mut pipeline, false, SILENCE_TIMEOUT)?;
            let triggered = Instant::now();
            tone.trigger();
            match watch.until(&mut pipeline, true, TRIAL_TIMEOUT)?.map(|at| (at - triggered).as_secs_f64() * 1000.0) {
                Some(ms) if PLAUSIBLE_MS.contains(&ms) => {
                    log::info!("Latency trial {trial}: {ms:.0} ms (tone → recognised A4)");
                    trials_ms.push(ms);
                    progress(ms);
                }
                Some(ms) => log::warn!("Latency trial {trial}: {ms:.0} ms rejected as implausible"),
                None => {
                    let level = pipeline.input().level_rms();
                    log::warn!("Latency trial {trial}: the tone was not recognised as A4 (level {level:.4})");
                }
            }
            watch.pause(GAP_BETWEEN_TRIALS)?;
        }

        let mut sorted = trials_ms.clone();
        sorted.sort_by(f64::total_cmp);
        let median_ms = sorted.get(sorted.len() / 2).copied().ok_or_else(|| {
            AudioError::Failed(text::get(
                "calibration.not_heard",
                "The calibration tone was not recognised by the microphone. Raise the speaker volume or the mic gain, or move the mic closer.",
            ))
        })?;
        Ok(LatencyResult { trials_ms, median_ms })
    }
}

/// Waiting that ends when the test is cancelled.
struct Watch<'a> {
    cancel: &'a AtomicBool,
}

impl Watch<'_> {
    fn pause(&self, length: Duration) -> Result<(), AudioError> {
        self.each_period(length, || None::<()>).map(|_| ())
    }

    /// Analyses in the game's rhythm until the tone is (or is no longer) what the pipeline hears. When that was, or
    /// `None` after the timeout.
    fn until(&self, pipeline: &mut MicPipeline, tone: bool, timeout: Duration) -> Result<Option<Instant>, AudioError> {
        self.each_period(timeout, || {
            let hears_tone = (pipeline.analyze().midi_note - TONE_MIDI).abs() < 0.5;
            (hears_tone == tone).then(Instant::now)
        })
    }

    fn each_period<T>(&self, timeout: Duration, mut tick: impl FnMut() -> Option<T>) -> Result<Option<T>, AudioError> {
        let mut due = Instant::now();
        let end = due + timeout;
        while due < end {
            due += ANALYZE_PERIOD;
            thread::sleep(due.saturating_duration_since(Instant::now()));
            if self.cancel.load(Relaxed) {
                return Err(AudioError::Cancelled);
            }
            if let Some(result) = tick() {
                return Ok(Some(result));
            }
        }
        Ok(None)
    }
}

/// The tone with 5 ms fades: no click that could look like an onset.
struct Tone {
    rate: f64,
    loudness: f32,
    length: usize,
    /// The next sample; `length` or more: silent.
    at: Arc<AtomicUsize>,
}

impl Tone {
    fn new(rate: f64, loudness: f32) -> Self {
        Self { rate, loudness, length: (rate * TONE_SEC) as usize, at: Arc::new(AtomicUsize::new(usize::MAX)) }
    }

    fn trigger(&self) {
        self.at.store(0, Relaxed);
    }

    fn callback(&self) -> OutputCallback {
        let (rate, loudness, length, next) = (self.rate, self.loudness, self.length, self.at.clone());
        let fade = (rate * 0.005) as f32;
        Box::new(move |interleaved, frames, channels, _| {
            let from = next.load(Relaxed);
            if from >= length {
                return;
            }
            for (at, frame) in (from..length).zip(interleaved.chunks_exact_mut(channels)) {
                let envelope = (at.min(length - at) as f32 / fade).min(1.0);
                let tone = loudness * envelope * (TAU * TONE_HZ * at as f64 / rate).sin() as f32;
                frame.iter_mut().take(2).for_each(|s| *s += tone);
            }
            next.store((from + frames).min(length), Relaxed);
        })
    }
}
