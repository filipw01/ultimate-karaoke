use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use uk_core::players::MicChannelSide;

use crate::dsp::SampleRing;

/// The noise gate judges this many frames at a time, counted from the stream's start, whatever amounts the driver
/// delivers: 10 ms at 48 kHz. Then the same recording always gives the same score.
pub const GATE_BLOCK: usize = 480;

/// The half of a player's signal chain that the audio callback runs: channel → input gain → level → noise gate. Shared
/// with the analysis ([`MicPipeline`](super::MicPipeline)), the monitor mix and the settings page.
pub struct MicInput {
    player_id: i32,
    channel: MicChannelSide,
    sample_rate_hz: f64,
    gain: AtomicF64,
    threshold: AtomicF64,
    /// What [`level_rms`](Self::level_rms) says.
    level_rms: AtomicF64,
    gated: AtomicBool,
    /// What [`take_peak`](Self::take_peak) says.
    peak: AtomicU64,
    /// Gained but not gated: the analysis applies the gate to the window it reads.
    samples: SampleRing,
    /// The verdict on each complete block still in `samples`, stored before its last sample is published.
    blocks: Box<[Verdict]>,
    /// Sum of squares of the block that is not full yet. Only the callback uses it.
    open_block: AtomicF64,
    monitor: SampleRing,
    /// The monitor is fed by [`process_monitor`](Self::process_monitor) alone: a phone's own way to the speakers.
    monitor_apart: AtomicBool,
    /// Sum of squares and length of the piece before, so that its gate judges 10 ms as the other one does.
    before_sum: AtomicF64,
    before_len: AtomicU64,
}

#[derive(Default)]
struct Verdict {
    rms: AtomicF64,
    gated: AtomicBool,
}

#[derive(Default)]
struct AtomicF64(AtomicU64);

impl AtomicF64 {
    fn new(value: f64) -> Self {
        Self(AtomicU64::new(value.to_bits()))
    }

    fn get(&self) -> f64 {
        f64::from_bits(self.0.load(Relaxed))
    }

    fn set(&self, value: f64) {
        self.0.store(value.to_bits(), Relaxed);
    }
}

impl MicInput {
    /// −50 dBFS.
    const DEFAULT_THRESHOLD: f64 = 0.003;

    pub(super) fn new(player_id: i32, channel: MicChannelSide, sample_rate_hz: f64) -> Self {
        // Half a second of history: enough for the monitor mixer to read behind the writer.
        let half_second = (sample_rate_hz / 2.0) as usize;
        Self {
            player_id,
            channel,
            sample_rate_hz,
            gain: AtomicF64::new(1.0),
            threshold: AtomicF64::new(Self::DEFAULT_THRESHOLD),
            level_rms: AtomicF64::default(),
            gated: AtomicBool::default(),
            peak: AtomicU64::default(),
            samples: SampleRing::new(half_second),
            blocks: (0..half_second / GATE_BLOCK + 2).map(|_| Verdict::default()).collect(),
            open_block: AtomicF64::default(),
            monitor: SampleRing::new(half_second),
            monitor_apart: AtomicBool::default(),
            before_sum: AtomicF64::default(),
            before_len: AtomicU64::default(),
        }
    }

    pub fn player_id(&self) -> i32 {
        self.player_id
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    /// 0.01–10, before the gate. USB singing mics differ a lot: SingStar ones need about 0.1.
    pub fn set_input_gain(&self, gain: f64) {
        self.gain.set(gain);
    }

    pub fn input_gain(&self) -> f64 {
        self.gain.get()
    }

    /// RMS after the gain below which a block is silence. The meter shows the same quantity, so its mark sits where the
    /// gate cuts.
    pub fn set_threshold(&self, rms: f64) {
        self.threshold.set(rms);
    }

    /// RMS of the last complete block after the gain, before the gate: for the meter.
    pub fn level_rms(&self) -> f64 {
        self.level_rms.get()
    }

    /// The last complete block was below the gate.
    pub fn is_gated(&self) -> bool {
        self.gated.load(Relaxed)
    }

    /// The loudest sample (0–1 and more) after the gain since the last call: at 1 the voice is distorted.
    pub fn take_peak(&self) -> f64 {
        f64::from_bits(self.peak.swap(0, Relaxed))
    }

    /// Gained and gated, for the monitor mix.
    pub fn monitor(&self) -> &SampleRing {
        &self.monitor
    }

    /// Set before it gets its first sound.
    pub fn set_monitor_apart(&self) {
        self.monitor_apart.store(true, Relaxed);
    }

    /// Audio thread: a piece for the speakers alone, with the same gain and gate. `scratch` holds at least as much.
    pub fn process_monitor(&self, samples: &[f32], scratch: &mut [f32]) {
        let mono = &mut scratch[..samples.len()];
        let gain = self.gain.get() as f32;
        mono.iter_mut().zip(samples).for_each(|(to, from)| *to = from * gain);
        let sum: f64 = mono.iter().map(|s| f64::from(s * s)).sum();
        let len = self.before_len.swap(mono.len() as u64, Relaxed) + mono.len() as u64;
        let before = self.before_sum.get();
        self.before_sum.set(sum);
        if ((before + sum) / len.max(1) as f64).sqrt() < self.threshold.get() {
            mono.fill(0.0);
        }
        self.monitor.write(mono);
    }

    /// The device is gone: the meter and the gate show silence, until it delivers again.
    pub(super) fn silence(&self) {
        self.level_rms.set(0.0);
        self.gated.store(true, Relaxed);
    }

    pub(super) fn total_written(&self) -> i64 {
        self.samples.total_written()
    }

    /// Audio thread: one block of the device, of which this player has one channel. `scratch` holds at least `frames`.
    pub fn process(&self, interleaved: &[f32], frames: usize, channels: usize, scratch: &mut [f32]) {
        let mono = &mut scratch[..frames];
        let gain = self.gain.get() as f32;
        for (sample, frame) in mono.iter_mut().zip(interleaved.chunks_exact(channels)) {
            *sample = pick(self.channel, frame) * gain;
        }
        note_peak(&self.peak, mono.iter().copied());

        let mut rest = &mut mono[..];
        while !rest.is_empty() {
            let written = self.samples.total_written();
            let left_in_block = GATE_BLOCK - written as usize % GATE_BLOCK;
            let (part, after) = rest.split_at_mut(left_in_block.min(rest.len()));
            if self.judge(written, part) {
                part.fill(0.0);
            }
            rest = after;
        }
        // At once, so `SampleRing::largest_write` tells the monitor how bursty the driver is.
        if !self.monitor_apart.load(Relaxed) {
            self.monitor.write(mono);
        }
    }

    /// Writes a piece of one gate block and says whether the gate cuts it.
    fn judge(&self, written: i64, part: &[f32]) -> bool {
        let sum = part.iter().fold(self.open_block.get(), |sum, s| sum + f64::from(s * s));
        let end = written + part.len() as i64;
        let in_block = (end - 1) as usize % GATE_BLOCK + 1;
        let rms = (sum / in_block as f64).sqrt();
        if in_block == GATE_BLOCK {
            let gated = rms < self.threshold.get();
            let verdict = self.verdict(end - 1);
            verdict.rms.set(rms);
            verdict.gated.store(gated, Relaxed);
            self.level_rms.set(rms);
            self.gated.store(gated, Relaxed);
            self.open_block.set(0.0);
            self.samples.write(part);
            return gated;
        }

        self.open_block.set(sum);
        if end < GATE_BLOCK as i64 {
            self.level_rms.set(rms);
        }
        self.samples.write(part);
        // Waiting for the block's end would delay what the singers hear, so the last 480 samples speak for it.
        let mut last = [0f32; GATE_BLOCK];
        let last = &mut last[..GATE_BLOCK.min(end as usize)];
        self.samples.read_latest(last);
        rms_of(last) < self.threshold.get()
    }

    fn verdict(&self, sample: i64) -> &Verdict {
        &self.blocks[sample as usize / GATE_BLOCK % self.blocks.len()]
    }

    /// The gated samples before `end`; false if they are not there (yet, or any more). The result depends on the samples
    /// alone, not on what was written after `end`.
    pub(super) fn read_gated(&self, end: i64, window: &mut [f32]) -> bool {
        if !self.samples.read_until(end, window) {
            return false;
        }
        let from = end - window.len() as i64;
        let trailing_rms = rms_of(&window[window.len().saturating_sub(GATE_BLOCK)..]);
        let mut at = from;
        while at < end {
            let block_end = (at / GATE_BLOCK as i64 + 1) * GATE_BLOCK as i64;
            let gated = if block_end <= end { self.verdict(at).gated.load(Relaxed) } else { trailing_rms < self.threshold.get() };
            let part_end = block_end.min(end);
            if gated {
                window[(at - from) as usize..(part_end - from) as usize].fill(0.0);
            }
            at = part_end;
        }
        true
    }

    /// [`level_rms`](Self::level_rms) as it was at `end`, up to half a second ago.
    pub(super) fn level_rms_at(&self, end: i64) -> f64 {
        let last_block = end / GATE_BLOCK as i64 * GATE_BLOCK as i64;
        let kept = last_block > 0 && last_block > self.total_written() - self.samples.capacity() as i64;
        if kept { self.verdict(last_block - 1).rms.get() } else { self.level_rms() }
    }
}

/// Non-negative floats sort like their bits.
pub(super) fn note_peak(peak: &AtomicU64, samples: impl Iterator<Item = f32>) {
    peak.fetch_max(samples.fold(0.0, |peak: f64, s| peak.max(f64::from(s.abs()))).to_bits(), Relaxed);
}

/// One player's sample out of a device's frame.
pub(super) fn pick(channel: MicChannelSide, frame: &[f32]) -> f32 {
    match (channel, frame) {
        (MicChannelSide::Mono, [left, right, ..]) => 0.5 * (left + right),
        (MicChannelSide::Right, [_, right, ..]) => *right,
        _ => frame[0],
    }
}

pub(super) fn rms_of(samples: &[f32]) -> f64 {
    (samples.iter().map(|s| f64::from(s * s)).sum::<f64>() / samples.len().max(1) as f64).sqrt()
}
