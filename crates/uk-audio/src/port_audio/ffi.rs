//! The part of PortAudio that is used, declared by hand from portaudio.h, pa_linux_alsa.h and pa_win_wasapi.h: there is
//! no header on the machines we build on, and the library is only looked for at runtime.

use std::env;
use std::ffi::{CStr, c_char, c_double, c_int, c_uint, c_ulong, c_void};
use std::path::PathBuf;
use std::sync::OnceLock;

use libloading::Library;

use crate::AudioError;

pub const FLOAT32: c_ulong = 1;
/// Our own mix stays below full scale or is meant to clip in the converter.
pub const CLIP_OFF: c_ulong = 1;
pub const ALSA: c_int = 8;
pub const WASAPI: c_int = 13;
pub const WASAPI_EXCLUSIVE: c_ulong = 1;
/// "The device is named in the host API's own stream info."
pub const USE_HOST_API_SPECIFIC_DEVICE: c_int = -2;

pub const INPUT_UNDERFLOW: c_ulong = 1;
pub const INPUT_OVERFLOW: c_ulong = 2;
pub const OUTPUT_UNDERFLOW: c_ulong = 4;
pub const OUTPUT_OVERFLOW: c_ulong = 8;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DeviceInfo {
    pub struct_version: c_int,
    pub name: *const c_char,
    pub host_api: c_int,
    pub max_input_channels: c_int,
    pub max_output_channels: c_int,
    pub default_low_input_latency: c_double,
    pub default_low_output_latency: c_double,
    pub default_high_input_latency: c_double,
    pub default_high_output_latency: c_double,
    pub default_sample_rate: c_double,
}

#[repr(C)]
pub struct HostApiInfo {
    pub struct_version: c_int,
    pub type_id: c_int,
    pub name: *const c_char,
    pub device_count: c_int,
    pub default_input_device: c_int,
    pub default_output_device: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StreamParameters {
    pub device: c_int,
    pub channel_count: c_int,
    pub sample_format: c_ulong,
    pub suggested_latency: c_double,
    pub host_api_specific_stream_info: *mut c_void,
}

/// Seconds on the driver's clock.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TimeInfo {
    pub input_adc: c_double,
    pub current: c_double,
    pub output_dac: c_double,
}

#[repr(C)]
pub struct StreamInfo {
    pub struct_version: c_int,
    pub input_latency: c_double,
    pub output_latency: c_double,
    pub sample_rate: c_double,
}

/// Version 1. The device string is read during `Pa_OpenStream`.
#[repr(C)]
pub struct AlsaStreamInfo {
    pub size: c_ulong,
    pub host_api_type: c_int,
    pub version: c_ulong,
    pub device_string: *const c_char,
}

/// Version 1. Copied during `Pa_OpenStream`.
#[repr(C)]
pub struct WasapiStreamInfo {
    pub size: c_ulong,
    pub host_api_type: c_int,
    pub version: c_ulong,
    pub flags: c_ulong,
    pub channel_mask: c_uint,
    pub host_processor_output: *mut c_void,
    pub host_processor_input: *mut c_void,
    pub thread_priority: c_int,
    pub stream_category: c_int,
    pub stream_option: c_int,
}

pub type StreamCallback =
    unsafe extern "C" fn(*const c_void, *mut c_void, c_ulong, *const TimeInfo, c_ulong, *mut c_void) -> c_int;

macro_rules! functions {
    ($($name:ident = $symbol:literal: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        pub struct PortAudio {
            $(pub $name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
            /// Keeps the functions valid.
            _library: Library,
        }

        impl PortAudio {
            /// # Safety
            /// `library` is PortAudio, version 19.
            unsafe fn from_library(library: Library) -> Result<Self, libloading::Error> {
                // SAFETY: the types are those of portaudio.h.
                unsafe { Ok(Self { $($name: *library.get($symbol)?,)* _library: library }) }
            }
        }
    };
}

functions! {
    initialize = b"Pa_Initialize\0": fn() -> c_int;
    terminate = b"Pa_Terminate\0": fn() -> c_int;
    version_text = b"Pa_GetVersionText\0": fn() -> *const c_char;
    error_text = b"Pa_GetErrorText\0": fn(c_int) -> *const c_char;
    device_count = b"Pa_GetDeviceCount\0": fn() -> c_int;
    device_info = b"Pa_GetDeviceInfo\0": fn(c_int) -> *const DeviceInfo;
    default_input_device = b"Pa_GetDefaultInputDevice\0": fn() -> c_int;
    default_output_device = b"Pa_GetDefaultOutputDevice\0": fn() -> c_int;
    host_api_info = b"Pa_GetHostApiInfo\0": fn(c_int) -> *const HostApiInfo;
    host_api_index = b"Pa_HostApiTypeIdToHostApiIndex\0": fn(c_int) -> c_int;
    open_stream = b"Pa_OpenStream\0": fn(*mut *mut c_void, *const StreamParameters, *const StreamParameters, c_double, c_ulong, c_ulong, StreamCallback, *mut c_void) -> c_int;
    start_stream = b"Pa_StartStream\0": fn(*mut c_void) -> c_int;
    stop_stream = b"Pa_StopStream\0": fn(*mut c_void) -> c_int;
    close_stream = b"Pa_CloseStream\0": fn(*mut c_void) -> c_int;
    is_stream_active = b"Pa_IsStreamActive\0": fn(*mut c_void) -> c_int;
    is_stream_stopped = b"Pa_IsStreamStopped\0": fn(*mut c_void) -> c_int;
    stream_info = b"Pa_GetStreamInfo\0": fn(*mut c_void) -> *const StreamInfo;
}

impl PortAudio {
    /// The library, loaded once for the process.
    pub fn get() -> Result<&'static Self, AudioError> {
        static LIBRARY: OnceLock<Result<PortAudio, String>> = OnceLock::new();
        LIBRARY.get_or_init(Self::load).as_ref().map_err(|e| AudioError::Failed(e.clone()))
    }

    fn load() -> Result<Self, String> {
        let mut errors = vec![];
        for path in candidates() {
            // SAFETY: loading PortAudio runs no code of its own that could interfere with ours.
            match unsafe { Library::new(&path).and_then(|library| Self::from_library(library)) } {
                Ok(library) => {
                    log::info!("PortAudio loaded from {}", path.display());
                    return Ok(library);
                }
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            }
        }
        Err(format!("PortAudio was not found ({})", errors.join("; ")))
    }

    pub fn check(&self, code: c_int) -> Result<(), AudioError> {
        // SAFETY: returns a constant string for every code.
        if code >= 0 { Ok(()) } else { Err(AudioError::Failed(format!("{} ({code})", text(unsafe { (self.error_text)(code) })))) }
    }
}

/// `$UK_PORTAUDIO`, then the app's own copy, then the system's.
fn candidates() -> Vec<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["portaudio.dll"]
    } else if cfg!(target_os = "macos") {
        &["libportaudio.2.dylib", "libportaudio.dylib"]
    } else {
        &["libportaudio.so.2", "libportaudio.so"]
    };
    let beside = env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_owned()));
    let folders = beside.iter().flat_map(|dir| [dir.clone(), dir.join("../Frameworks")]);
    let own = folders.flat_map(|dir| names.iter().map(move |n| dir.join(n))).filter(|path| path.exists());
    #[cfg(target_os = "macos")]
    let own = own.chain(["/opt/homebrew/lib/libportaudio.2.dylib", "/usr/local/lib/libportaudio.2.dylib"].map(PathBuf::from));
    env::var_os("UK_PORTAUDIO").map(PathBuf::from).into_iter().chain(own).chain(names.iter().map(PathBuf::from)).collect()
}

pub fn text(p: *const c_char) -> String {
    // SAFETY: PortAudio's strings end with a zero and stay until the next `Pa_Terminate`; this copies at once.
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}
