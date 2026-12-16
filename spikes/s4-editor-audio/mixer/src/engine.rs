//! The mixer on a PortAudio stream.
use crate::clock::{Heard, Published, Smoother, now_us};
use crate::mixer::{Mixer, Remote};
use crate::song::Song;
use s3_mics::portaudio::{Backend, Line};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, AtomicU64, Ordering::{Acquire, Relaxed, Release}};

/// What every callback reported, for the analysis afterwards. Filled without allocating.
pub struct Log {
    rows: Vec<[AtomicU64; 5]>,
    len: AtomicUsize,
}

#[derive(Clone, Copy)]
pub struct LogRow {
    /// Frames given to the driver before this block.
    pub frame: f64,
    /// When the driver says its first frame is heard, unsmoothed.
    pub reported_us: f64,
    pub smoothed_us: f64,
    pub position_sec: f64,
    pub speed: f64,
}

impl Log {
    fn new(n: usize) -> Log {
        Log { rows: (0..n).map(|_| Default::default()).collect(), len: AtomicUsize::new(0) }
    }
    fn push(&self, r: LogRow) {
        let n = self.len.load(Relaxed);
        if let Some(row) = self.rows.get(n) {
            for (a, v) in row.iter().zip([r.frame, r.reported_us, r.smoothed_us, r.position_sec, r.speed]) {
                a.store(v.to_bits(), Relaxed);
            }
            self.len.store(n + 1, Release);
        }
    }
    pub fn rows(&self) -> Vec<LogRow> {
        self.rows[..self.len.load(Acquire)].iter().map(|r| [0, 1, 2, 3, 4].map(|i| f64::from_bits(r[i].load(Relaxed)))).map(|[frame, reported_us, smoothed_us, position_sec, speed]| LogRow { frame, reported_us, smoothed_us, position_sec, speed }).collect()
    }
}

pub struct EditorAudio {
    pub remote: Remote,
    pub heard: Arc<Published>,
    pub log: Arc<Log>,
    pub line: Line,
}

/// Asks PipeWire for a cycle of 512 frames as long as a stream of this process plays. Without it another program's long
/// cycle (2048 frames: libmpv, browsers) stays, and a small output buffer starves for good. Call first in `main`,
/// before any thread exists.
pub fn force_short_cycle() {
    if cfg!(target_os = "linux") && std::env::var_os("PIPEWIRE_QUANTUM").is_none() {
        unsafe { std::env::set_var("PIPEWIRE_QUANTUM", "512/48000") };
    }
}

/// The rate the device runs at: load the song with it.
pub fn device_rate(backend: &Backend, device: &str) -> Result<u32, String> {
    Ok(backend.find(device).ok_or(format!("no device {device}"))?.default_sample_rate_hz as u32)
}

impl EditorAudio {
    /// `buffer_sec`: least output buffer, 0 = the device's low default. `log_blocks`: how many callbacks to keep.
    pub fn open(backend: &Backend, device: &str, song: Arc<Song>, buffer_sec: f64, log_blocks: usize) -> Result<EditorAudio, String> {
        let (mut mixer, remote) = Mixer::new(song);
        let rate = mixer.rate() as f64;
        let (heard, log) = (Arc::new(Published::default()), Arc::new(Log::new(log_blocks)));
        let (h, l) = (heard.clone(), log.clone());
        let mut smooth = Smoother::new(rate);
        now_us();
        let (mut frame, mut last, mut jump) = (0f64, Heard::default(), 0f64);
        let line = backend.open_output_buffered(device, 0, buffer_sec, Box::new(move |out, frames, channels, time| {
            // "Heard at" on our own clock: only the difference of two driver times is used.
            let reported = now_us() + (time.output_dac - time.current) * 1e6;
            let smoothed = smooth.block(reported, frames);
            // Rendered first, so a command takes effect in what is published; the position is the first frame's.
            mixer.prepare();
            let (position, speed) = mixer.position();
            let region = mixer.region().unwrap_or((0, 0));
            let mut now = Heard { at_us: smoothed, position_sec: position / rate, speed, loop_start_sec: region.0 as f64 / rate, loop_end_sec: region.1 as f64 / rate, jump, jump_at_us: last.jump_at_us };
            if speed != last.speed || now.loop_end_sec != last.loop_end_sec || (now.position_sec - last.position_at(smoothed)).abs() > 0.02 {
                jump += 1.0;
                now.jump = jump;
                now.jump_at_us = smoothed;
            }
            last = now;
            h.set(now);
            l.push(LogRow { frame, reported_us: reported, smoothed_us: smoothed, position_sec: now.position_sec, speed });
            mixer.render(out, channels);
            frame += frames as f64;
        })).map_err(|e| e.to_string())?;
        Ok(EditorAudio { remote, heard, log, line })
    }
}
