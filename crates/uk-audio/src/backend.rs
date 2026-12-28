use std::fmt;

use uk_core::localization::text;

/// An audio device as the backend sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioDevice {
    /// The device's name, which stays the same when it is plugged in again (PortAudio's indexes do not). A second one
    /// of the same name gets " (2)". On Linux without ALSA's card number, which changes
    /// ([`stable_id`](crate::port_audio::stable_id)).
    pub id: String,
    /// As the driver says it.
    pub name: String,
    pub max_input_channels: usize,
    pub max_output_channels: usize,
    pub default_sample_rate_hz: f64,
    pub is_default_input: bool,
    pub is_default_output: bool,
}

impl AudioDevice {
    pub fn is_input(&self) -> bool {
        self.max_input_channels > 0
    }

    pub fn is_output(&self) -> bool {
        self.max_output_channels > 0
    }
}

/// How a microphone can be had now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum InputAccess {
    #[default]
    Direct,
    /// The sound server has it open, so we get it from there, as every other program does (Linux).
    Shared { with: String },
    /// Another program has it open and does not share it.
    InUse { by: Option<String> },
    /// It is there, nobody uses it, and it still does not open.
    Refused,
}

impl InputAccess {
    /// Nothing comes from it now, though it is plugged in.
    pub fn is_blocked(&self) -> bool {
        matches!(self, Self::InUse { .. } | Self::Refused)
    }

    /// How much older the sound is when it arrives than from the device itself. Measured with PipeWire at our short cycle:
    /// 20.2 ms, the same beside a program with a long one (`README.md`).
    pub fn later_ms(&self) -> f64 {
        if matches!(self, Self::Shared { .. }) { 20.0 } else { 0.0 }
    }

    /// For the interface, in its language; nothing to say about a device that is just there.
    pub fn note(&self) -> Option<String> {
        Some(match self {
            Self::Direct => return None,
            Self::Shared { with } => {
                text::format("mic.shared", "Shared with other programs through {0}", &[with.as_str().into()])
            }
            Self::InUse { by: Some(by) } => text::format("mic.in_use", "In use by {0}", &[by.as_str().into()]),
            Self::InUse { by: None } => text::get("mic.in_use_unknown", "In use by another program"),
            Self::Refused => text::get("mic.refused", "Cannot be opened"),
        })
    }
}

/// When a block's first frame is (input: was) at the converter, on the core's clock ([`clock::now_us`](crate::clock)).
/// Output: usually a little in the future, because the block goes through the driver's buffer first.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BlockTime {
    pub at_us: f64,
}

/// `(interleaved, frames, channels, time)`, on the driver's realtime thread: must not allocate, lock, log or panic.
pub type InputCallback = Box<dyn FnMut(&[f32], usize, usize, &BlockTime) + Send>;

/// Adds to `interleaved`, which comes zeroed. The same rules.
pub type OutputCallback = Box<dyn FnMut(&mut [f32], usize, usize, &BlockTime) + Send>;

/// An open stream. Dropping it stops and closes it, after the stop timeout at the latest.
pub trait AudioLine: Send + Sync {
    /// False once the stream stopped on its own: the device was unplugged.
    fn is_active(&self) -> bool;
    fn sample_rate_hz(&self) -> f64;
    fn channels(&self) -> usize;
    /// The delay the driver reports for this stream.
    fn latency_sec(&self) -> f64;
    fn stats(&self) -> LineStats;
    /// An input whose sound is placed late for the scoring has a second stream for the speakers, as soon as it is there:
    /// mono, at [`sample_rate_hz`](Self::sample_rate_hz). `false`: it has none, the speakers take the first one.
    fn set_monitor(&self, _callback: InputCallback) -> bool {
        false
    }
}

/// Counted in the callback since the stream opened. Each under- and overflow is a drop-out one can hear.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LineStats {
    pub callbacks: u64,
    pub input_underflows: u32,
    pub input_overflows: u32,
    pub output_underflows: u32,
    pub output_overflows: u32,
    pub largest_block: usize,
    /// From the first callback to the last, and the frames between them.
    pub ran_sec: f64,
    pub frames: u64,
    /// From asking the driver to start to the first callback. `None` until the second one.
    pub first_block_ms: Option<f64>,
    /// The longest time one callback took in our code.
    pub longest_ms: f64,
    /// Our code panicked: the stream plays silence since then.
    pub failed: bool,
}

impl LineStats {
    /// 1 = as fast as it should. Less: the device played gaps of silence in between, which it does not count as
    /// drop-outs. `None` in the first two seconds.
    pub fn speed(&self, sample_rate_hz: f64) -> Option<f64> {
        (self.ran_sec > 2.0).then(|| self.frames as f64 / self.ran_sec / sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OutputOptions {
    /// First channel of a stereo pair on an interface with more outputs. The callback writes only that pair.
    pub channel_offset: usize,
    /// `None`: the device's own.
    pub sample_rate_hz: Option<f64>,
    /// The buffer is at least this long; 0 = the shortest the device takes.
    pub min_latency_sec: f64,
}

/// Devices and streams. Everything else takes sound out of callbacks through lock-free buffers.
pub trait AudioBackend: Send + Sync {
    fn devices(&self) -> Vec<AudioDevice>;

    /// Reads the list again. Only possible while no stream is open (PortAudio has to start over); false otherwise.
    fn refresh_devices(&self) -> bool;

    /// By id, or by an id or name from older settings.
    fn find(&self, device_id: &str) -> Option<AudioDevice>;

    /// The inputs that are plugged in now, read without starting over, so also while streams are open. `None` where the
    /// system cannot say (all but Linux).
    fn live_inputs(&self) -> Option<Vec<AudioDevice>> {
        None
    }

    /// Like [`find`](Self::find), and also for a device that was listed before and is unplugged now.
    fn last_seen(&self, device_id: &str) -> Option<AudioDevice> {
        self.find(device_id)
    }

    /// How the microphone can be had, as of the last look at the devices; an open one: how it is had. Returns at once.
    fn input_access(&self, _device_id: &str) -> InputAccess {
        InputAccess::Direct
    }

    /// How much later than a device's own sound this one's arrives, on top of what [`InputAccess::later_ms`] says of
    /// the way it is had: a phone's samples are held back for the Wi-Fi.
    fn later_ms(&self, device_id: &str) -> f64 {
        self.input_access(device_id).later_ms()
    }

    /// It is there to sing into and nothing comes from it just now: a phone in a call, locked, or out of the Wi-Fi.
    fn is_silent(&self, _device_id: &str) -> bool {
        false
    }

    /// The output id that plays on a sound server's sink (Linux: PipeWire or PulseAudio, by the sink's name). It is not
    /// in [`devices`](Self::devices), but [`find`](Self::find) and [`open_output`](Self::open_output) take it.
    fn sink_output_id(&self, sink_name: &str) -> Option<String>;

    /// Up to `channels` inputs at the device's own rate. One of [`live_inputs`](Self::live_inputs) opens also if the list
    /// was not read again since it was plugged in, and one that the sound server has open is had from there.
    fn open_input(&self, device_id: &str, channels: usize, callback: InputCallback) -> Result<Box<dyn AudioLine>, AudioError>;

    fn open_output(
        &self,
        device_id: &str,
        options: OutputOptions,
        callback: OutputCallback,
    ) -> Result<Box<dyn AudioLine>, AudioError>;
}

/// Printed in the interface's language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioError {
    /// The driver did not answer in time (a switched-off wireless mic, a program that holds the device). The device is
    /// left out until the call returns; everything else keeps working.
    NotResponding(String),
    Failed(String),
    Cancelled,
}

impl AudioError {
    pub(crate) fn missing(device_id: &str) -> Self {
        Self::Failed(text::format("audio.device_missing", "Audio device not found: {0}", &[device_id.into()]))
    }
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotResponding(device) => f.write_str(&text::format(
                "audio.device_not_responding",
                "{0} does not respond. Is it switched on? An app that changes sound or microphones (e.g. a volume mixer) may be holding it.",
                &[device.as_str().into()],
            )),
            Self::Failed(message) => f.write_str(message),
            Self::Cancelled => f.write_str("cancelled"),
        }
    }
}

impl std::error::Error for AudioError {}
