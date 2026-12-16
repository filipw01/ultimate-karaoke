//! Port of `Mics/MicPipeline.cs`: channel pick → input gain → RMS gate → level → ring → YIN → median of 5.
//! Split in two halves, because Rust wants to know who owns what: [`MicInput`] is shared with the audio callback
//! (atomics only), [`MicPipeline`] belongs to the analysis thread.
use crate::pitch::{PitchRingBuffer, hz_to_midi};
use crate::ring::SampleRing;
use crate::yin::YinDetector;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

pub const WINDOW_SIZE: usize = 2048;
const MIN_CLARITY: f64 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelSide {
    Mono,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchSample {
    pub player_id: i32,
    /// Smoothed, whole semitones; −1 = no pitch.
    pub midi_note: f64,
    pub frequency_hz: f64,
    pub clarity: f64,
    pub level: f64,
}

impl PitchSample {
    pub fn bits(&self) -> [u64; 4] {
        [self.midi_note, self.frequency_hz, self.clarity, self.level].map(f64::to_bits)
    }
}

struct AtomicF64(AtomicU64);
impl AtomicF64 {
    fn new(v: f64) -> Self {
        AtomicF64(AtomicU64::new(v.to_bits()))
    }
    fn get(&self) -> f64 {
        f64::from_bits(self.0.load(Relaxed))
    }
    fn set(&self, v: f64) {
        self.0.store(v.to_bits(), Relaxed)
    }
}

/// The audio thread's half.
pub struct MicInput {
    channel: ChannelSide,
    sample_rate_hz: f64,
    gain: AtomicF64,
    threshold: AtomicF64,
    level_rms: AtomicF64,
    gated: AtomicBool,
    ring: SampleRing,
    /// Gained, gated mono samples for the monitor mixer.
    pub monitor: SampleRing,
}

impl MicInput {
    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }
    /// 0.01–10, before the gate.
    pub fn set_input_gain(&self, v: f64) {
        self.gain.set(v)
    }
    /// Noise gate on the block's RMS, linear, after the gain. Default 0.003 (−50 dBFS).
    pub fn set_threshold(&self, v: f64) {
        self.threshold.set(v)
    }
    /// RMS of the last block, after the gain, before the gate.
    pub fn level_rms(&self) -> f64 {
        self.level_rms.get()
    }
    pub fn is_gated(&self) -> bool {
        self.gated.load(Relaxed)
    }

    /// Audio thread: picks this player's channel out of the device's interleaved block. `scratch` holds `frames`.
    pub fn process(&self, interleaved: &[f32], frames: usize, channels: usize, scratch: &mut [f32]) {
        let mono = &mut scratch[..frames];
        let gain = self.gain.get() as f32;
        let ch = (self.channel == ChannelSide::Right && channels > 1) as usize;
        let mix = self.channel == ChannelSide::Mono && channels > 1;
        let mut sum_sq = 0f64;
        for (m, f) in mono.iter_mut().zip(interleaved.chunks_exact(channels)) {
            let s = if mix { 0.5 * (f[0] + f[1]) } else { f[ch] } * gain;
            *m = s;
            sum_sq += (s * s) as f64;
        }
        let rms = (sum_sq / frames.max(1) as f64).sqrt();
        self.level_rms.set(rms);

        // The gate works on the quantity the meter shows, so the marker in the UI sits where the gate cuts.
        let gated = rms < self.threshold.get();
        self.gated.store(gated, Relaxed);
        if gated {
            mono.fill(0.0);
        }
        self.ring.write(mono);
        self.monitor.write(mono);
    }
}

/// The analysis thread's half, one per player.
pub struct MicPipeline {
    player_id: i32,
    input: Arc<MicInput>,
    window: Vec<f32>,
    yin: YinDetector,
    smoother: PitchRingBuffer,
    last_midi: f64,
}

impl MicPipeline {
    pub fn new(player_id: i32, channel: ChannelSide, sample_rate_hz: f64) -> Self {
        // Half a second of history: enough for the monitor mixer to read behind the writer.
        let half_second = (sample_rate_hz / 2.0) as usize;
        MicPipeline {
            player_id,
            input: Arc::new(MicInput {
                channel,
                sample_rate_hz,
                gain: AtomicF64::new(1.0),
                threshold: AtomicF64::new(0.003),
                level_rms: AtomicF64::new(0.0),
                gated: AtomicBool::new(false),
                ring: SampleRing::new(half_second),
                monitor: SampleRing::new(half_second),
            }),
            window: vec![0.0; WINDOW_SIZE],
            yin: YinDetector::new(WINDOW_SIZE, sample_rate_hz),
            smoother: PitchRingBuffer::new(),
            last_midi: -1.0,
        }
    }

    pub fn input(&self) -> &Arc<MicInput> {
        &self.input
    }
    pub fn player_id(&self) -> i32 {
        self.player_id
    }
    pub fn last_midi_note(&self) -> f64 {
        self.last_midi
    }

    /// Every 33 ms: YIN on the latest window, then the median.
    pub fn analyze(&mut self) -> PitchSample {
        let (mut freq, mut clarity, mut midi) = (0.0, 0.0, -1.0);
        if self.input.ring.read_latest(&mut self.window) {
            (freq, clarity) = self.yin.detect(&self.window);
            // YIN on an all-zero (gated) window gives a spurious "perfect" period.
            let silent = self.window.iter().step_by(64).all(|v| *v == 0.0);
            let voiced = freq > 0.0 && clarity >= MIN_CLARITY && !silent;
            self.smoother.push(if voiced { hz_to_midi(freq).round_ties_even() } else { -1.0 });
            midi = self.smoother.median();
        }
        self.last_midi = midi;
        PitchSample { player_id: self.player_id, midi_note: midi, frequency_hz: freq, clarity, level: self.input.level_rms() }
    }

    pub fn reset(&mut self) {
        self.smoother.reset();
    }
}
