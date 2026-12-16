//! Port of `Mics/MicEngine.cs`: one stream per physical device, its channels fanned out to the players' pipelines,
//! and a 30 Hz analysis thread.
use crate::pipeline::{ChannelSide, MicInput, MicPipeline, PitchSample};
use crate::portaudio::{Backend, Line};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const ANALYZE_PERIOD: Duration = Duration::from_millis(33);

pub struct MicSlot {
    pub player_id: i32,
    pub device: String,
    pub side: ChannelSide,
    pub input_gain: f64,
    pub threshold: f64,
}

pub struct MicEngine {
    pub lines: Vec<Line>,
    pub inputs: Vec<(i32, Arc<MicInput>)>,
    /// Device and reason; the other players run without them.
    pub failed: Vec<(String, String)>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl MicEngine {
    /// `analyzed` runs on the analysis thread after every pass.
    pub fn start(backend: &Backend, slots: &[MicSlot], mut analyzed: impl FnMut(&[PitchSample]) + Send + 'static) -> MicEngine {
        let mut e = MicEngine { lines: vec![], inputs: vec![], failed: vec![], stop: Arc::default(), thread: None };
        let mut pipelines = vec![];
        let mut devices: Vec<&str> = slots.iter().map(|s| s.device.as_str()).collect();
        devices.sort_unstable();
        devices.dedup();
        for device in devices {
            let Some(info) = backend.find(device).filter(|d| d.max_input_channels > 0) else {
                e.failed.push((device.into(), "not found".into()));
                continue;
            };
            let mut pipes = vec![];
            for slot in slots.iter().filter(|s| s.device == device) {
                let p = MicPipeline::new(slot.player_id, slot.side, info.default_sample_rate_hz);
                p.input().set_input_gain(slot.input_gain);
                p.input().set_threshold(slot.threshold);
                pipes.push(p);
            }
            let inputs: Vec<_> = pipes.iter().map(|p| p.input().clone()).collect();
            match backend.open_input(device, 2, fan_out(inputs)) {
                Ok(line) => {
                    e.lines.push(line);
                    e.inputs.extend(pipes.iter().map(|p| (p.player_id(), p.input().clone())));
                    pipelines.extend(pipes);
                }
                Err(err) => e.failed.push((device.into(), err.to_string())),
            }
        }
        if !pipelines.is_empty() {
            let stop = e.stop.clone();
            e.thread = Some(thread::spawn(move || {
                let mut samples = Vec::with_capacity(pipelines.len());
                ticks(&stop, || {
                    samples.clear();
                    samples.extend(pipelines.iter_mut().map(MicPipeline::analyze));
                    analyzed(&samples);
                });
            }));
        }
        e
    }
}

impl Drop for MicEngine {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The input callback of one device: every player's channel from the same block.
pub fn fan_out(inputs: Vec<Arc<MicInput>>) -> crate::portaudio::InputFn {
    // Sized for the largest block PortAudio hands us; 4096 frames is far above any default.
    let mut scratch = vec![0f32; 4096];
    Box::new(move |samples, frames, channels, _| {
        let frames = frames.min(scratch.len());
        for p in &inputs {
            p.process(samples, frames, channels, &mut scratch);
        }
    })
}

/// Calls `f` every [`ANALYZE_PERIOD`] until `stop`; missed ticks are skipped, the grid stays.
pub fn ticks(stop: &AtomicBool, mut f: impl FnMut()) {
    let start = Instant::now();
    let mut n = 1u32;
    loop {
        let due = start + ANALYZE_PERIOD * n;
        thread::sleep(due.saturating_duration_since(Instant::now()));
        if stop.load(Relaxed) {
            return;
        }
        f();
        n = ((start.elapsed().as_micros() / ANALYZE_PERIOD.as_micros()) as u32 + 1).max(n + 1);
    }
}
