use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::Relaxed, Ordering::SeqCst};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rtrb::{Consumer, Producer, RingBuffer};
use uk_core::localization::text;
use uk_core::players::{MicBinding, MicChannelSide};

use super::mic_input::{note_peak, pick};
use crate::wav::WavWriter;
use crate::{AudioBackend, AudioError, AudioLine, BlockTime};

/// How long the disk may take before samples are lost.
const BUFFER_SEC: f64 = 2.0;

/// One microphone into WAV files, for singing a passage again in the editor. The mic stays open between takes, so a take
/// starts on the sample. What is recorded is the mic as it is: no gain, no gate.
pub struct Recorder {
    line: Box<dyn AudioLine>,
    shared: Arc<Shared>,
    /// Given to the take's writer and back.
    samples: Option<Consumer<f32>>,
    take: Option<Writer>,
}

struct Writer {
    path: PathBuf,
    thread: JoinHandle<(Consumer<f32>, std::io::Result<()>)>,
}

/// What was recorded.
#[derive(Debug, Clone, PartialEq)]
pub struct Take {
    pub frames: u64,
    /// More than 0: the disk was too slow and the take has a gap.
    pub dropped_frames: u64,
    /// When the first frame was at the microphone, on the core's clock. Add the mic's own delay to place it.
    pub started_at_us: f64,
    pub sample_rate_hz: u32,
}

#[derive(Default)]
struct Shared {
    recording: AtomicBool,
    /// The callback is inside a block that it may be recording.
    in_block: AtomicBool,
    level_rms: AtomicU64,
    peak: AtomicU64,
    from_us: AtomicU64,
    /// Infinity: until stopped.
    until_us: AtomicU64,
    started_at_us: AtomicU64,
    /// Frames still to record; −1: the take has not begun.
    left: AtomicI64,
    frames: AtomicU64,
    dropped: AtomicU64,
}

impl Recorder {
    pub fn open(backend: &dyn AudioBackend, mic: &MicBinding) -> Result<Self, AudioError> {
        let device = backend.find(&mic.device_id).filter(|d| d.is_input()).ok_or_else(|| AudioError::missing(&mic.device_id))?;
        let rate = device.default_sample_rate_hz;
        let (mut producer, consumer) = RingBuffer::new((rate * BUFFER_SEC) as usize);
        let shared = Arc::new(Shared::default());
        let (callback_shared, channel) = (shared.clone(), mic.channel);
        let callback = move |interleaved: &[f32], _: usize, channels: usize, time: &BlockTime| {
            callback_shared.on_block(&mut producer, interleaved, channels, channel, time, rate);
        };
        let line = backend.open_input(&device.id, 2, Box::new(callback))?;
        Ok(Self { line, shared, samples: Some(consumer), take: None })
    }

    /// RMS of the last block: for a meter before and during a take.
    pub fn level_rms(&self) -> f64 {
        f64::from_bits(self.shared.level_rms.load(Relaxed))
    }

    /// The loudest sample since the last call.
    pub fn take_peak(&self) -> f64 {
        f64::from_bits(self.shared.peak.swap(0, Relaxed))
    }

    /// What the driver adds between the microphone and our callback.
    pub fn latency_sec(&self) -> f64 {
        self.line.latency_sec()
    }

    /// False once the mic is gone.
    pub fn is_active(&self) -> bool {
        self.line.is_active()
    }

    /// Records what is at the microphone from `from_us` (in the past: from now) to `until_us` on the core's clock, or
    /// until [`finish`](Self::finish). An existing file is overwritten.
    pub fn record(&mut self, path: &Path, from_us: f64, until_us: Option<f64>) -> Result<(), AudioError> {
        self.cancel();
        let rate = self.line.sample_rate_hz() as u32;
        let failed = |e: std::io::Error| AudioError::Failed(format!("{}: {e}", path.display()));
        let mut wav = WavWriter::create(path, rate, 1).map_err(failed)?;
        let Some(mut samples) = self.samples.take() else { return Err(failed(std::io::Error::other("the writer is gone"))) };
        while samples.pop().is_ok() {}

        let shared = self.shared.clone();
        shared.from_us.store(from_us.to_bits(), Relaxed);
        shared.until_us.store(until_us.unwrap_or(f64::INFINITY).to_bits(), Relaxed);
        shared.left.store(-1, Relaxed);
        shared.frames.store(0, Relaxed);
        shared.dropped.store(0, Relaxed);
        shared.recording.store(true, SeqCst);
        let thread = thread::spawn(move || {
            let mut result = Ok(());
            loop {
                // Read before the ring: what is in it then is all there will be.
                let last = !shared.recording.load(SeqCst) && !shared.in_block.load(SeqCst);
                if let Ok(chunk) = samples.read_chunk(samples.slots()) {
                    let (a, b) = chunk.as_slices();
                    result = result.and_then(|()| wav.write(a)).and_then(|()| wav.write(b));
                    chunk.commit_all();
                }
                if last {
                    return (samples, result.and_then(|()| wav.finish()));
                }
                thread::sleep(Duration::from_millis(10));
            }
        });
        self.take = Some(Writer { path: path.to_owned(), thread });
        Ok(())
    }

    /// The take has all it was asked for. Never without an end.
    pub fn is_complete(&self) -> bool {
        self.take.is_some() && self.shared.left.load(Relaxed) == 0
    }

    /// Ends the take and completes the file.
    pub fn finish(&mut self) -> Result<Take, AudioError> {
        let nothing = || AudioError::Failed(text::get("recorder.nothing", "Nothing is being recorded."));
        let path = self.take.as_ref().map(|t| t.path.clone()).ok_or_else(nothing)?;
        self.stop().map_err(|e| {
            let _ = fs::remove_file(&path);
            AudioError::Failed(format!("{}: {e}", path.display()))
        })?;
        Ok(Take {
            frames: self.shared.frames.load(Relaxed),
            dropped_frames: self.shared.dropped.load(Relaxed),
            started_at_us: f64::from_bits(self.shared.started_at_us.load(Relaxed)),
            sample_rate_hz: self.line.sample_rate_hz() as u32,
        })
    }

    /// Ends the take, if there is one, and deletes its file.
    pub fn cancel(&mut self) {
        if let Some(path) = self.take.as_ref().map(|t| t.path.clone()) {
            let _ = self.stop();
            let _ = fs::remove_file(path);
        }
    }

    fn stop(&mut self) -> std::io::Result<()> {
        self.shared.recording.store(false, SeqCst);
        let Some(writer) = self.take.take() else { return Ok(()) };
        let (samples, result) = writer.thread.join().map_err(|_| std::io::Error::other("the writer failed"))?;
        self.samples = Some(samples);
        result
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Shared {
    /// Audio thread.
    fn on_block(
        &self,
        samples: &mut Producer<f32>,
        interleaved: &[f32],
        channels: usize,
        channel: MicChannelSide,
        time: &BlockTime,
        rate: f64,
    ) {
        let frames = interleaved.chunks_exact(channels);
        let sum: f64 = frames.clone().map(|f| f64::from(pick(channel, f)).powi(2)).sum();
        self.level_rms.store((sum / frames.len().max(1) as f64).sqrt().to_bits(), Relaxed);

        note_peak(&self.peak, frames.clone().map(|f| pick(channel, f)));

        // With `stop` and the writer: whoever sees `recording` still on is seen by them in here.
        self.in_block.store(true, SeqCst);
        if self.recording.load(SeqCst) {
            self.take_block(samples, frames, channel, time, rate);
        }
        self.in_block.store(false, SeqCst);
    }

    fn take_block(
        &self,
        samples: &mut Producer<f32>,
        mut frames: std::slice::ChunksExact<'_, f32>,
        channel: MicChannelSide,
        time: &BlockTime,
        rate: f64,
    ) {
        let get = |value: &AtomicU64| f64::from_bits(value.load(Relaxed));
        let mut left = self.left.load(Relaxed);
        if left < 0 {
            let skip = ((get(&self.from_us) - time.at_us) / 1e6 * rate).round().max(0.0) as usize;
            if skip >= frames.len() {
                return;
            }
            if skip > 0 {
                frames.nth(skip - 1);
            }
            // From here on samples are counted: the driver's times jitter, the samples do not.
            let started_at_us = time.at_us + skip as f64 / rate * 1e6;
            self.started_at_us.store(started_at_us.to_bits(), Relaxed);
            left = ((get(&self.until_us) - started_at_us) / 1e6 * rate).round().max(0.0) as i64;
        }
        for frame in frames.take(left as usize) {
            left -= 1;
            let counter = if samples.push(pick(channel, frame)).is_ok() { &self.frames } else { &self.dropped };
            counter.fetch_add(1, Relaxed);
        }
        self.left.store(left, Relaxed);
    }
}
