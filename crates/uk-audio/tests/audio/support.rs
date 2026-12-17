//! A backend without devices whose callbacks the tests call by hand, and voices to sing into it.

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use uk_audio::mics::{MicInput, MicPipeline};
use uk_audio::{
    AudioBackend, AudioDevice, AudioError, AudioLine, BlockTime, InputAccess, InputCallback, LineStats, OutputCallback,
    OutputOptions,
};
use uk_core::players::MicChannelSide;

pub fn device(id: &str, inputs: usize, outputs: usize, rate: f64) -> AudioDevice {
    AudioDevice {
        id: id.into(),
        name: id.into(),
        max_input_channels: inputs,
        max_output_channels: outputs,
        default_sample_rate_hz: rate,
        is_default_input: false,
        is_default_output: false,
    }
}

#[derive(Default)]
pub struct FakeBackend {
    pub devices: Mutex<Vec<AudioDevice>>,
    /// What each open input or output was given, by device.
    pub inputs: Mutex<Vec<(String, usize, InputCallback)>>,
    pub output: Mutex<Option<OutputCallback>>,
    pub output_options: Mutex<Option<OutputOptions>>,
    /// Devices whose driver does not answer, and ones that refuse.
    pub hanging: Vec<String>,
    pub refusing: Vec<String>,
    pub open_lines: Arc<AtomicU32>,
    /// Turned off: every stream looks stopped (unplugged).
    pub active: Arc<AtomicBool>,
    /// What the system says is plugged in, if it says it.
    pub live: Mutex<Option<Vec<String>>>,
    pub access: Mutex<HashMap<String, InputAccess>>,
    /// Callbacks every stream says it had.
    pub callbacks: Arc<AtomicU64>,
    /// The rest of what it says.
    pub stats: Arc<Mutex<LineStats>>,
    pub refreshed: AtomicU32,
    pub opened: AtomicU32,
}

impl FakeBackend {
    pub fn new(devices: Vec<AudioDevice>) -> Self {
        Self { devices: Mutex::new(devices), active: Arc::new(AtomicBool::new(true)), ..Self::default() }
    }

    /// From now on the system says what is plugged in: these.
    pub fn plugged_in(&self, ids: &[&str]) {
        *self.live.lock().unwrap() = Some(ids.iter().map(|id| (*id).to_owned()).collect());
    }

    fn line(&self, rate: f64, channels: usize) -> Box<dyn AudioLine> {
        self.open_lines.fetch_add(1, SeqCst);
        self.opened.fetch_add(1, SeqCst);
        let (open, active, callbacks) = (self.open_lines.clone(), self.active.clone(), self.callbacks.clone());
        Box::new(FakeLine { rate, channels, open, active, callbacks, stats: self.stats.clone() })
    }

    fn check(&self, id: &str) -> Result<AudioDevice, AudioError> {
        if self.hanging.iter().any(|d| d == id) {
            return Err(AudioError::NotResponding(id.into()));
        }
        if self.refusing.iter().any(|d| d == id) || matches!(self.input_access(id), InputAccess::InUse { .. }) {
            return Err(AudioError::Failed("refused".into()));
        }
        self.find(id).ok_or_else(|| AudioError::Failed("missing".into()))
    }

    /// Calls the open output once; the left channel's samples.
    pub fn pull(&self, frames: usize, channels: usize) -> Vec<f32> {
        let mut out = vec![0f32; frames * channels];
        let mut output = self.output.lock().unwrap();
        output.as_mut().expect("an open output")(&mut out, frames, channels, &BlockTime::default());
        out
    }

    /// One block for an open input.
    pub fn push(&self, device: &str, interleaved: &[f32], channels: usize, time: &BlockTime) {
        for (_, _, callback) in self.inputs.lock().unwrap().iter_mut().filter(|(id, _, _)| id == device) {
            callback(interleaved, interleaved.len() / channels, channels, time);
        }
    }
}

impl AudioBackend for FakeBackend {
    fn devices(&self) -> Vec<AudioDevice> {
        self.devices.lock().unwrap().clone()
    }

    fn refresh_devices(&self) -> bool {
        self.refreshed.fetch_add(1, SeqCst);
        self.open_lines.load(SeqCst) == 0
    }

    fn find(&self, device_id: &str) -> Option<AudioDevice> {
        self.devices().into_iter().find(|d| d.id == device_id)
    }

    fn live_inputs(&self) -> Option<Vec<AudioDevice>> {
        let live = self.live.lock().unwrap().clone()?;
        Some(self.devices().into_iter().filter(|d| live.contains(&d.id)).collect())
    }

    fn input_access(&self, device_id: &str) -> InputAccess {
        self.access.lock().unwrap().get(device_id).cloned().unwrap_or_default()
    }

    fn sink_output_id(&self, _sink_name: &str) -> Option<String> {
        None
    }

    fn open_input(&self, device_id: &str, channels: usize, callback: InputCallback) -> Result<Box<dyn AudioLine>, AudioError> {
        let info = self.check(device_id)?;
        let mut inputs = self.inputs.lock().unwrap();
        inputs.retain(|(id, _, _)| id != device_id);
        inputs.push((device_id.into(), channels, callback));
        Ok(self.line(info.default_sample_rate_hz, channels))
    }

    fn open_output(
        &self,
        device_id: &str,
        options: OutputOptions,
        callback: OutputCallback,
    ) -> Result<Box<dyn AudioLine>, AudioError> {
        let info = self.check(device_id)?;
        *self.output_options.lock().unwrap() = Some(options);
        *self.output.lock().unwrap() = Some(callback);
        Ok(self.line(info.default_sample_rate_hz, options.channel_offset + 2))
    }
}

struct FakeLine {
    rate: f64,
    channels: usize,
    open: Arc<AtomicU32>,
    active: Arc<AtomicBool>,
    callbacks: Arc<AtomicU64>,
    stats: Arc<Mutex<LineStats>>,
}

impl AudioLine for FakeLine {
    fn is_active(&self) -> bool {
        self.active.load(SeqCst)
    }
    fn sample_rate_hz(&self) -> f64 {
        self.rate
    }
    fn channels(&self) -> usize {
        self.channels
    }
    fn latency_sec(&self) -> f64 {
        0.0
    }
    fn stats(&self) -> LineStats {
        LineStats { callbacks: self.callbacks.load(SeqCst), ..*self.stats.lock().unwrap() }
    }
}

impl Drop for FakeLine {
    fn drop(&mut self) {
        self.open.fetch_sub(1, SeqCst);
    }
}

/// A pipeline without a gate.
pub fn pipeline(player_id: i32, channel: MicChannelSide, rate: f64) -> MicPipeline {
    let pipeline = MicPipeline::new(player_id, channel, rate);
    pipeline.input().set_threshold(0.0);
    pipeline
}

pub fn process(input: &MicInput, interleaved: &[f32], channels: usize) {
    let frames = interleaved.len() / channels;
    input.process(interleaved, frames, channels, &mut vec![0f32; frames]);
}

pub fn tone(hz: f64, rate: f64, frames: usize, amplitude: f64) -> Vec<f32> {
    (0..frames).map(|i| (amplitude * (TAU * hz * i as f64 / rate).sin()) as f32).collect()
}

pub fn interleave(left: &[f32], right: &[f32]) -> Vec<f32> {
    left.iter().zip(right).flat_map(|(l, r)| [*l, *r]).collect()
}

/// Uniform noise in −1…1, the same every time.
pub struct Noise(pub u64);

impl Noise {
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as f32 / (1u64 << 31) as f32 * 2.0 - 1.0
    }
}

/// The notes [`singer`] sings, MIDI, one every half second.
pub const SUNG: [f64; 10] = [57.0, 60.0, 64.0, 62.0, 69.0, 67.0, 48.0, 72.0, 55.0, 59.0];

/// Something like a voice: harmonics, vibrato, breath, rests between the notes, every third note so quiet that it
/// hovers around the default gate.
pub fn singer(rate: f64, seconds: f64) -> Vec<f32> {
    let mut noise = Noise(0x2545_F491_4F6C_DD1D);
    let mut phase = 0.0;
    (0..(rate * seconds) as usize)
        .map(|i| {
            let t = i as f64 / rate;
            let (note, into) = ((t / 0.5) as usize, t % 0.5);
            let midi = SUNG[note % SUNG.len()] + 0.3 * (TAU * 5.5 * t).sin();
            phase = (phase + 440.0 * ((midi - 69.0) / 12.0).exp2() / rate) % 1.0;
            let envelope = if into < 0.4 { (into / 0.02).min(1.0) * ((0.4 - into) / 0.03).min(1.0) } else { 0.0 };
            let loudness = if note % 3 == 2 { 0.012 } else { 0.25 };
            let voice: f64 =
                [0.5, 0.35, 0.25, 0.15, 0.08].iter().enumerate().map(|(h, a)| a * (TAU * phase * (h + 1) as f64).sin()).sum();
            (loudness * envelope * voice + 0.0015 * f64::from(noise.next())) as f32
        })
        .collect()
}
