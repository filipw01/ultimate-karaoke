use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use uk_core::players::mix_scale;

use crate::dsp::{SampleRing, SoftLimiter};
use crate::mics::MicInput;
use crate::{AudioBackend, AudioDevice, AudioLine, OutputCallback, OutputOptions};

/// The players' gated mics on one stereo pair of the game's output, so the singers hear themselves. Mics and output may
/// run at different rates; a linear resampler bridges them. A limiter on their sum keeps shouting, feedback and a mix turned
/// far up from blasting or clipping.
///
/// The output opens once a mic is audible ([`open_if_audible`](Self::open_if_audible)), because most evenings none is.
pub struct MonitorMixer {
    backend: Arc<dyn AudioBackend>,
    target: Option<Target>,
    line: Option<Box<dyn AudioLine>>,
    failed: bool,
}

struct Target {
    device: AudioDevice,
    channel_offset: usize,
    mics: Vec<Mic>,
}

struct Mic {
    input: Arc<MicInput>,
    controls: Arc<Controls>,
}

/// Set by the interface, read by the callback, and back.
struct Controls {
    gain: AtomicU32,
    muted: AtomicBool,
    /// Jumps back to the lead because the reader was about to run dry, or fell far behind. Each is a small click.
    starved: AtomicU32,
    far_behind: AtomicU32,
}

impl Controls {
    fn new() -> Self {
        let gain = AtomicU32::new(1f32.to_bits());
        Self { gain, muted: AtomicBool::default(), starved: AtomicU32::default(), far_behind: AtomicU32::default() }
    }

    /// 0 if it is not to be heard.
    fn gain(&self) -> f32 {
        if self.muted.load(Relaxed) { 0.0 } else { f32::from_bits(self.gain.load(Relaxed)) }
    }
}

impl MonitorMixer {
    pub fn new(backend: Arc<dyn AudioBackend>) -> Self {
        Self { backend, target: None, line: None, failed: false }
    }

    /// Started and not refused by the device. The output itself may still wait for an audible mic.
    pub fn is_running(&self) -> bool {
        self.target.is_some() && !self.failed
    }

    /// Prepares mixing these mics. Set gains and mutes, then [`open_if_audible`](Self::open_if_audible).
    pub fn start(&mut self, output_device_id: &str, channel_offset: usize, inputs: &[Arc<MicInput>]) {
        self.stop();
        let Some(device) = self.backend.find(output_device_id).filter(AudioDevice::is_output) else {
            log::warn!("Monitor output missing: {output_device_id}");
            return;
        };
        let mics = inputs.iter().map(|input| Mic { input: input.clone(), controls: Arc::new(Controls::new()) }).collect();
        self.target = Some(Target { device, channel_offset, mics });
        self.failed = false;
    }

    /// Opens the output if a mic would be heard now. It stays open when they are muted again: opening it during a song
    /// can click.
    pub fn open_if_audible(&mut self) {
        let Some(target) = &self.target else { return };
        if self.line.is_some() || self.failed || target.mics.iter().all(|m| m.controls.gain() <= 0.0) {
            return;
        }
        let rate = target.device.default_sample_rate_hz;
        let options =
            OutputOptions { channel_offset: target.channel_offset, sample_rate_hz: Some(rate), ..OutputOptions::default() };
        match self.backend.open_output(&target.device.id, options, target.callback(rate)) {
            Ok(line) => {
                log::info!("Monitor mixer started on {} ({} mics)", target.device.id, target.mics.len());
                self.line = Some(line);
            }
            Err(e) => {
                log::error!("Cannot open monitor output {}: {e}", target.device.id);
                self.failed = true;
            }
        }
    }

    /// The MIX factor, 0 to [`mix_scale::max_gain`].
    pub fn set_gain(&self, player_id: i32, gain: f64) {
        self.each(player_id, |c| c.gain.store((gain.clamp(0.0, mix_scale::max_gain()) as f32).to_bits(), Relaxed));
    }

    pub fn set_muted(&self, player_id: i32, muted: bool) {
        self.each(player_id, |c| c.muted.store(muted, Relaxed));
    }

    /// Audition one input without closing the others or interrupting their meters.
    pub fn audition(&mut self, heard: Option<i32>) {
        if let Some(target) = &self.target {
            for mic in &target.mics {
                mic.controls.muted.store(Some(mic.input.player_id()) != heard, Relaxed);
            }
        }
        self.open_if_audible();
    }

    fn each(&self, player_id: i32, set: impl Fn(&Controls)) {
        let mics = self.target.iter().flat_map(|t| &t.mics);
        mics.filter(|m| m.input.player_id() == player_id).for_each(|m| set(&m.controls));
    }

    /// The open output, if it is open.
    pub fn line(&self) -> Option<&dyn AudioLine> {
        self.line.as_deref()
    }

    pub fn stop(&mut self) {
        self.line = None;
        for mic in self.target.take().iter().flat_map(|t| &t.mics) {
            let (starved, behind) = (mic.controls.starved.load(Relaxed), mic.controls.far_behind.load(Relaxed));
            if starved + behind > 0 {
                let (player, block) = (mic.input.player_id(), mic.input.monitor().largest_write());
                log::warn!(
                    "Monitor: player {player} jumped {starved}× (ran dry) and {behind}× (fell behind); largest mic block {block}"
                );
            }
        }
    }
}

impl Target {
    fn callback(&self, output_rate: f64) -> OutputCallback {
        let mut sources: Vec<Source> = self.mics.iter().map(|m| Source::new(m, m.input.sample_rate_hz() / output_rate)).collect();
        let mut limiter = SoftLimiter::new(output_rate);
        let pair = self.channel_offset..self.channel_offset + 2;
        Box::new(move |interleaved, frames, channels, _| {
            for source in &mut sources {
                source.track(frames);
                source.heard = source.controls.gain();
                if source.heard <= 0.0 {
                    source.skip(frames);
                }
            }
            for frame in interleaved.chunks_exact_mut(channels) {
                let heard = sources.iter_mut().filter(|s| s.heard > 0.0);
                let sample = limiter.process(heard.map(|s| s.next() * s.heard).sum());
                if let Some(pair) = frame.get_mut(pair.clone()) {
                    pair.iter_mut().for_each(|s| *s += sample);
                }
            }
        })
    }
}

/// Reads one mic's ring at the output's rate. The mic writes in bursts (its block size), the output reads in its own,
/// and their clocks drift apart. So the reader stays a lead behind the writer that covers both blocks, and changes its
/// speed by at most ±0.3 %, which nobody hears, to hold it. A fixed lead of 512 samples ran dry with USB blocks of 512
/// and more: gaps, heard as a metallic voice.
struct Source {
    input: Arc<MicInput>,
    controls: Arc<Controls>,
    /// The gain of this output block. 0: not heard.
    heard: f32,
    /// Input samples per output sample: nominal, and changed to hold the lead.
    ratio: f64,
    step: f64,
    /// The next input sample to play. Negative until the lead exists.
    position: f64,
    /// The lead, smoothed.
    lead: f64,
    /// The largest output block so far, in input samples: macOS asks for varying amounts.
    largest_read: f64,
    /// What running dry has taught: more lead.
    learned: f64,
    /// All the mic had written at the last look, how many looks ago that was, and what was learned until then.
    written: i64,
    looks_without: u32,
    learned_before: f64,
    buffer: Vec<f32>,
    buffer_start: i64,
    buffer_length: usize,
}

impl Source {
    const MARGIN: f64 = 128.0;
    const LEARN_STEP: f64 = 480.0;
    /// About 50 ms.
    const MAX_LEARNED: f64 = 2400.0;
    /// USB mics deliver 256–1024 at a time. More is a stall, not a block.
    const MAX_BURST: usize = 2048;
    const MAX_NUDGE: f64 = 0.003;
    /// A mic that has written nothing for so many blocks of the output (over 40 ms) was unplugged.
    const GONE_AFTER: u32 = 4;

    fn new(mic: &Mic, ratio: f64) -> Self {
        Self {
            input: mic.input.clone(),
            controls: mic.controls.clone(),
            heard: 0.0,
            ratio,
            step: ratio,
            position: -1.0,
            lead: 0.0,
            largest_read: 0.0,
            learned: 0.0,
            written: 0,
            looks_without: 0,
            learned_before: 0.0,
            buffer: vec![0.0; 8192],
            buffer_start: 0,
            buffer_length: 0,
        }
    }

    fn ring(&self) -> &SampleRing {
        self.input.monitor()
    }

    /// Once per callback: places the reader and sets its speed.
    fn track(&mut self, output_frames: usize) {
        let written = self.ring().total_written();
        let read = output_frames as f64 * self.ratio;
        self.largest_read = self.largest_read.max(read);
        if written == self.written {
            self.looks_without += 1;
        } else {
            (self.written, self.looks_without, self.learned_before) = (written, 0, self.learned);
        }
        let burst = self.ring().largest_write().min(Self::MAX_BURST) as f64;
        let target = burst + 1.5 * self.largest_read + Self::MARGIN + self.learned;
        if self.position < 0.0 {
            // Started right after the mics, the ring is nearly empty: wait until the lead is there. The same for a mic
            // that is gone, until it is back.
            if written as f64 >= target && self.looks_without < Self::GONE_AFTER {
                self.place(written, target);
            }
            return;
        }

        let lead = written as f64 - self.position;
        if lead < read + 2.0 && self.looks_without >= Self::GONE_AFTER {
            // Not its driver's rhythm: nothing to learn, and what it heard last must not be repeated.
            self.learned = self.learned_before;
            self.position = -1.0;
        } else if lead < read + 2.0 {
            self.controls.starved.fetch_add(1, Relaxed);
            self.learned = (self.learned + Self::LEARN_STEP).min(Self::MAX_LEARNED);
            self.place(written, target + Self::LEARN_STEP);
        } else if lead > self.ring().capacity() as f64 / 2.0 {
            self.controls.far_behind.fetch_add(1, Relaxed);
            self.place(written, target);
        } else {
            self.lead += 0.05 * (lead - self.lead);
            let nudge = ((self.lead - target) / target * 0.01).clamp(-Self::MAX_NUDGE, Self::MAX_NUDGE);
            self.step = self.ratio * (1.0 + nudge);
        }
    }

    fn place(&mut self, written: i64, lead: f64) {
        self.position = written as f64 - lead;
        self.lead = lead;
        self.step = self.ratio;
    }

    fn skip(&mut self, frames: usize) {
        if self.position >= 0.0 {
            self.position += frames as f64 * self.step;
        }
    }

    fn next(&mut self) -> f32 {
        if self.position < 0.0 {
            return 0.0;
        }
        let index = self.position.floor();
        let fraction = (self.position - index) as f32;
        let (a, b) = (self.sample(index as i64), self.sample(index as i64 + 1));
        self.position += self.step;
        a + (b - a) * fraction
    }

    fn sample(&mut self, index: i64) -> f32 {
        let buffered = |s: &Self| (s.buffer_start..s.buffer_start + s.buffer_length as i64).contains(&index);
        if !buffered(self) {
            if index >= self.ring().total_written() {
                return 0.0;
            }
            self.buffer_start = index;
            self.buffer_length = self.input.monitor().read_from(index, &mut self.buffer);
        }
        if self.buffer_length == 0 { 0.0 } else { self.buffer[(index - self.buffer_start) as usize] }
    }
}
