//! Port of `Monitor/MonitorMixer.cs`: the players' gated mics into one stereo pair. The reader keeps a lead behind each
//! mic's writer that covers both block sizes and nudges its speed by at most ±0.3 % to hold it.
use crate::pipeline::MicInput;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

const MARGIN: f64 = 128.0;
/// Added to the lead each time the reader ran dry, up to ~50 ms.
const LEARN_STEP: f64 = 480.0;
const MAX_LEARNED: f64 = 2400.0;
/// Bigger bursts are stalls, not blocks.
const MAX_BURST: usize = 2048;
const MAX_NUDGE: f64 = 0.003;

pub struct Controls {
    gain: AtomicU32,
    muted: AtomicBool,
    starved: AtomicU64,
    far_behind: AtomicU64,
}

impl Controls {
    /// Mix only turns a mic down (0–1); boosting is the input gain's job.
    pub fn set_gain(&self, v: f32) {
        self.gain.store(v.clamp(0.0, 1.0).to_bits(), Relaxed)
    }
    pub fn set_muted(&self, v: bool) {
        self.muted.store(v, Relaxed)
    }
    /// Jumps back to the lead (ran dry, fell far behind): each one a small click.
    pub fn jumps(&self) -> (u64, u64) {
        (self.starved.load(Relaxed), self.far_behind.load(Relaxed))
    }
}

/// Moved into the output callback; the interface keeps the [`Controls`].
pub struct MonitorMixer {
    channel_offset: usize,
    sources: Vec<Source>,
}

impl MonitorMixer {
    pub fn new(out_rate: f64, channel_offset: usize, mics: &[Arc<MicInput>]) -> Self {
        MonitorMixer { channel_offset, sources: mics.iter().map(|m| Source::new(m.clone(), m.sample_rate_hz() / out_rate)).collect() }
    }

    pub fn controls(&self, i: usize) -> Arc<Controls> {
        self.sources[i].controls.clone()
    }

    /// Audio thread: adds to `interleaved`.
    pub fn on_output(&mut self, interleaved: &mut [f32], frames: usize, channels: usize) {
        for s in &mut self.sources {
            s.track(frames);
            let gain = f32::from_bits(s.controls.gain.load(Relaxed));
            if s.controls.muted.load(Relaxed) || gain <= 0.0 {
                if s.pos >= 0.0 {
                    s.pos += frames as f64 * s.step;
                }
                continue;
            }
            for f in interleaved.chunks_exact_mut(channels).take(frames) {
                let v = s.next() * gain;
                f[self.channel_offset] += v;
                f[self.channel_offset + 1] += v;
            }
        }
    }
}

struct Source {
    mic: Arc<MicInput>,
    controls: Arc<Controls>,
    ratio: f64,
    step: f64,
    /// Absolute read position in input samples; −1 until the lead exists.
    pos: f64,
    fill: f64,
    max_per_callback: f64,
    learned: f64,
    buf: Vec<f32>,
    buf_start: i64,
    buf_len: usize,
}

impl Source {
    fn new(mic: Arc<MicInput>, ratio: f64) -> Self {
        let controls = Arc::new(Controls { gain: AtomicU32::new(1f32.to_bits()), muted: AtomicBool::new(false), starved: AtomicU64::new(0), far_behind: AtomicU64::new(0) });
        Source { mic, controls, ratio, step: ratio, pos: -1.0, fill: 0.0, max_per_callback: 0.0, learned: 0.0, buf: vec![0.0; 8192], buf_start: 0, buf_len: 0 }
    }

    fn track(&mut self, out_frames: usize) {
        let ring = &self.mic.monitor;
        let written = ring.total_written();
        let per_callback = out_frames as f64 * self.ratio;
        self.max_per_callback = self.max_per_callback.max(per_callback);
        let mut target = ring.largest_write().min(MAX_BURST) as f64 + 1.5 * self.max_per_callback + MARGIN + self.learned;
        if self.pos < 0.0 {
            if written as f64 >= target {
                self.resync(written, target);
            }
            return;
        }
        let fill = written as f64 - self.pos;
        if fill < per_callback + 2.0 {
            self.controls.starved.fetch_add(1, Relaxed);
            self.learned = (self.learned + LEARN_STEP).min(MAX_LEARNED);
            target += LEARN_STEP;
            self.resync(written, target);
        } else if fill > ring.capacity() as f64 / 2.0 {
            self.controls.far_behind.fetch_add(1, Relaxed);
            self.resync(written, target);
        } else {
            self.fill += 0.05 * (fill - self.fill);
            let nudge = ((self.fill - target) / target * 0.01).clamp(-MAX_NUDGE, MAX_NUDGE);
            self.step = self.ratio * (1.0 + nudge);
        }
    }

    fn resync(&mut self, written: i64, target: f64) {
        self.pos = written as f64 - target;
        self.fill = target;
        self.step = self.ratio;
    }

    fn next(&mut self) -> f32 {
        if self.pos < 0.0 {
            return 0.0;
        }
        let i = self.pos.floor() as i64;
        let frac = (self.pos - i as f64) as f32;
        let a = self.sample(i);
        let b = self.sample(i + 1);
        self.pos += self.step;
        a + (b - a) * frac
    }

    fn sample(&mut self, mut index: i64) -> f32 {
        if index < self.buf_start || index >= self.buf_start + self.buf_len as i64 {
            let ring = &self.mic.monitor;
            let written = ring.total_written();
            if index >= written {
                return 0.0;
            }
            let oldest = written - ring.capacity() as i64;
            if index < oldest {
                index = oldest;
                self.pos = oldest as f64;
            }
            self.buf_start = index;
            self.buf_len = ring.read_from(index, &mut self.buf);
            if self.buf_len == 0 {
                return 0.0;
            }
        }
        self.buf[(index - self.buf_start) as usize]
    }
}
