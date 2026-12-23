//! One open stream and the callback the driver calls.

use std::ffi::{c_int, c_ulong, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::slice;
use std::sync::Arc;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize};
use std::time::Instant;

use super::backend::Shared;
use super::ffi::{self, StreamParameters, TimeInfo};
use crate::clock::now_us;
use crate::realtime::realtime;
use crate::{AudioError, AudioLine, BlockTime, InputCallback, LineStats, OutputCallback};

pub enum Callback {
    Input(InputCallback),
    Output(OutputCallback),
}

/// What `Pa_OpenStream` is asked for.
pub struct Request {
    pub parameters: StreamParameters,
    pub sample_rate_hz: f64,
    /// 0: the driver's.
    pub block_frames: usize,
}

/// Belongs to the callback while the stream exists.
struct State {
    channels: usize,
    callback: Callback,
    counters: Arc<Counters>,
}

#[derive(Default)]
struct Counters {
    callbacks: AtomicU64,
    input_underflows: AtomicU32,
    input_overflows: AtomicU32,
    output_underflows: AtomicU32,
    output_overflows: AtomicU32,
    largest_block: AtomicUsize,
    frames: AtomicU64,
    /// When the driver was asked to start.
    start_us: AtomicU64,
    first_us: AtomicU64,
    last_us: AtomicU64,
    longest_ns: AtomicU64,
    failed: AtomicBool,
}

/// The handles `Pa_OpenStream` gave us and we gave it.
struct Handles {
    stream: *mut c_void,
    state: *mut State,
}

// SAFETY: PortAudio's functions for a stream may be called from any thread; `state` is touched only by the callback until
// the stream is closed.
unsafe impl Send for Handles {}
unsafe impl Sync for Handles {}

pub struct Stream {
    owner: Arc<Shared>,
    device_id: String,
    handles: Handles,
    channels: usize,
    sample_rate_hz: f64,
    latency_sec: f64,
    counters: Arc<Counters>,
}

impl Stream {
    /// Tries the requests in turn; with the number of the one that was accepted. Under the backend's lock: the caller
    /// counts the stream as open.
    pub fn open(
        owner: Arc<Shared>,
        device_id: &str,
        callback: Callback,
        requests: &[Request],
    ) -> Result<(Self, usize), AudioError> {
        let pa = owner.port_audio;
        let is_input = matches!(callback, Callback::Input(_));
        let counters = Arc::new(Counters::default());
        let state = Box::into_raw(Box::new(State { channels: 0, callback, counters: counters.clone() }));
        let mut refused = AudioError::missing(device_id);
        for (n, request) in requests.iter().enumerate() {
            let channels = request.parameters.channel_count as usize;
            let parameters = &raw const request.parameters;
            let (input, output) = if is_input { (parameters, ptr::null()) } else { (ptr::null(), parameters) };
            let mut stream = ptr::null_mut();
            // SAFETY: no stream uses `state` yet; the pointers in `parameters` live as long as `requests`.
            let code = unsafe {
                (*state).channels = channels;
                let (rate, block) = (request.sample_rate_hz, request.block_frames as c_ulong);
                (pa.open_stream)(&raw mut stream, input, output, rate, block, ffi::CLIP_OFF, on_callback, state.cast())
            };
            match pa.check(code) {
                Ok(()) => {
                    // SAFETY: the stream is open.
                    let info = unsafe { &*(pa.stream_info)(stream) };
                    let latency_sec = if is_input { info.input_latency } else { info.output_latency };
                    let handles = Handles { stream, state };
                    let (device_id, sample_rate_hz) = (device_id.to_owned(), info.sample_rate);
                    return Ok((Self { owner, device_id, handles, channels, sample_rate_hz, latency_sec, counters }, n));
                }
                Err(e) => refused = AudioError::Failed(format!("{device_id}: {e}")),
            }
        }
        // SAFETY: refused streams never call back.
        drop(unsafe { Box::from_raw(state) });
        Err(refused)
    }

    /// Starts the callbacks: the call that can block in the driver.
    pub fn start(&self) -> Result<(), AudioError> {
        let pa = self.owner.port_audio;
        self.counters.start_us.store(now_us().to_bits(), Relaxed);
        // SAFETY: the stream is open.
        pa.check(unsafe { (pa.start_stream)(self.handles.stream) })
            .map_err(|e| AudioError::Failed(format!("{}: {e}", self.device_id)))
    }
}

impl AudioLine for Stream {
    fn is_active(&self) -> bool {
        // SAFETY: the stream is open.
        unsafe { (self.owner.port_audio.is_stream_active)(self.handles.stream) == 1 }
    }

    fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    fn channels(&self) -> usize {
        self.channels
    }

    fn latency_sec(&self) -> f64 {
        self.latency_sec
    }

    fn stats(&self) -> LineStats {
        let c = &self.counters;
        // First: the time read after it is then never older than these frames.
        let frames = c.frames.load(Acquire);
        let us = |time: &AtomicU64| f64::from_bits(time.load(Relaxed));
        LineStats {
            callbacks: c.callbacks.load(Relaxed),
            input_underflows: c.input_underflows.load(Relaxed),
            input_overflows: c.input_overflows.load(Relaxed),
            output_underflows: c.output_underflows.load(Relaxed),
            output_overflows: c.output_overflows.load(Relaxed),
            largest_block: c.largest_block.load(Relaxed),
            ran_sec: (us(&c.last_us) - us(&c.first_us)) / 1e6,
            frames,
            first_block_ms: (frames > 0).then(|| (us(&c.first_us) - us(&c.start_us)) / 1e3),
            longest_ms: c.longest_ns.load(Relaxed) as f64 / 1e6,
            failed: c.failed.load(Relaxed),
        }
    }
}

impl Drop for Stream {
    /// Returns after the stop timeout at the latest; a stop the driver holds finishes later.
    fn drop(&mut self) {
        let stats = self.stats();
        if stats.failed {
            log::error!("The audio callback failed on {}; it played silence from then on", self.device_id);
        }
        if stats.input_underflows + stats.input_overflows + stats.output_underflows + stats.output_overflows > 0 {
            log::warn!("{}: drop-outs: {stats:?}", self.device_id);
        }
        if let Some(speed) = stats.speed(self.sample_rate_hz).filter(|speed| *speed < 0.9) {
            log::warn!("{}: ran at {:.0} % speed, with gaps of silence: {stats:?}", self.device_id, speed * 100.0);
        }
        let (owner, handles) = (self.owner.clone(), Handles { ..self.handles });
        let device_id = self.device_id.clone();
        self.owner.watchdog.stop(&self.device_id, move || {
            let handles = handles;
            let pa = owner.port_audio;
            // SAFETY: the last use of the stream. Once it is closed the callback has run for the last time, so the
            // state is ours again. Errors are ignored: the device may be gone, and closing still frees the handle.
            unsafe {
                if (pa.is_stream_stopped)(handles.stream) == 0 {
                    (pa.stop_stream)(handles.stream);
                }
                (pa.close_stream)(handles.stream);
                drop(Box::from_raw(handles.state));
            }
            owner.stream_closed(&device_id);
        });
    }
}

/// A block's first frame on our clock. Only a difference of two driver times is used, because the driver's clock is
/// its own business; one that makes no sense (some report zeros) counts as "now".
fn at_us(difference_sec: f64) -> BlockTime {
    let plausible = difference_sec.abs() < 2.0;
    BlockTime { at_us: now_us() + if plausible { difference_sec * 1e6 } else { 0.0 } }
}

/// # Safety
/// Called by PortAudio with the buffers of a stream whose user data is a [`State`].
unsafe extern "C" fn on_callback(
    input: *const c_void,
    output: *mut c_void,
    frames: c_ulong,
    time: *const TimeInfo,
    flags: c_ulong,
    user: *mut c_void,
) -> c_int {
    let started = Instant::now();
    // SAFETY: only this callback uses the state while the stream is open, and it is never called twice at once.
    let state = unsafe { &mut *user.cast::<State>() };
    let (frames, channels, counters) = (frames as usize, state.channels, &state.counters);
    let now = now_us().to_bits();
    let is_first = counters.callbacks.fetch_add(1, Relaxed) == 0;
    if is_first {
        counters.first_us.store(now, Relaxed);
    }
    counters.last_us.store(now, Relaxed);
    if !is_first {
        // Those of the first block were not yet asked for at that time.
        counters.frames.fetch_add(frames as u64, Release);
    }
    counters.largest_block.fetch_max(frames, Relaxed);
    for (flag, counter) in [
        (ffi::INPUT_UNDERFLOW, &counters.input_underflows),
        (ffi::INPUT_OVERFLOW, &counters.input_overflows),
        (ffi::OUTPUT_UNDERFLOW, &counters.output_underflows),
        (ffi::OUTPUT_OVERFLOW, &counters.output_overflows),
    ] {
        if flags & flag != 0 {
            counter.fetch_add(1, Relaxed);
        }
    }

    // SAFETY: the buffers hold `frames` frames of 32-bit floats, interleaved, as asked for when opening.
    let (input, mut output, time) = unsafe {
        let samples = frames * channels;
        (
            (!input.is_null()).then(|| slice::from_raw_parts(input.cast::<f32>(), samples)),
            (!output.is_null()).then(|| slice::from_raw_parts_mut(output.cast::<f32>(), samples)),
            time.as_ref(),
        )
    };
    if let Some(output) = &mut output {
        output.fill(0.0);
    }
    if !counters.failed.load(Relaxed) {
        // A panic must not reach the driver's thread, where it would end the process: a bug in our code costs this
        // stream's sound, never the party.
        let callback = &mut state.callback;
        let result = catch_unwind(AssertUnwindSafe(|| {
            realtime(|| match (callback, input, &mut output) {
                (Callback::Input(callback), Some(input), _) => {
                    callback(input, frames, channels, &at_us(time.map_or(0.0, |t| t.input_adc - t.current)));
                }
                (Callback::Output(callback), _, Some(output)) => {
                    callback(output, frames, channels, &at_us(time.map_or(0.0, |t| t.output_dac - t.current)));
                }
                _ => {}
            });
        }));
        if result.is_err() {
            counters.failed.store(true, Relaxed);
            if let Some(output) = output {
                output.fill(0.0);
            }
        }
    }
    counters.longest_ns.fetch_max(started.elapsed().as_nanos() as u64, Relaxed);
    0
}
