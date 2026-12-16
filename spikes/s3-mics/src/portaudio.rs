//! Port of `PortAudio/PortAudioBackend.cs`. PortAudio is loaded at runtime (`libloading`); the declarations are written
//! by hand from portaudio.h, pa_linux_alsa.h and pa_win_wasapi.h (19.7).
use crate::rt_alloc::realtime;
use crate::watchdog::{DeviceWatchdog, OpenError};
use libloading::Library;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_double, c_int, c_long, c_uint, c_ulong, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const OUTPUT_BLOCK_FRAMES: usize = 512;
const START_TIMEOUT: Duration = Duration::from_secs(4);
const STOP_TIMEOUT: Duration = Duration::from_secs(3);
/// Exclusive mode hands the device period straight to the callback; 10 ms keeps a slow PC from dropping blocks.
const EXCLUSIVE_INPUT_LATENCY_SEC: f64 = 0.010;

// ── Declarations ──

const PA_FLOAT32: c_ulong = 1;
const PA_CLIP_OFF: c_ulong = 1;
const PA_ALSA: c_int = 8;
const PA_WASAPI: c_int = 13;
const PA_WIN_WASAPI_EXCLUSIVE: c_ulong = 1;
const PA_USE_HOST_API_SPECIFIC_DEVICE: c_int = -2;

#[repr(C)]
#[derive(Clone, Copy)]
struct PaDeviceInfo {
    struct_version: c_int,
    name: *const c_char,
    host_api: c_int,
    max_input_channels: c_int,
    max_output_channels: c_int,
    default_low_input_latency: c_double,
    default_low_output_latency: c_double,
    default_high_input_latency: c_double,
    default_high_output_latency: c_double,
    default_sample_rate: c_double,
}

#[repr(C)]
struct PaHostApiInfo {
    struct_version: c_int,
    type_id: c_int,
    name: *const c_char,
    device_count: c_int,
    default_input_device: c_int,
    default_output_device: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PaStreamParameters {
    device: c_int,
    channel_count: c_int,
    sample_format: c_ulong,
    suggested_latency: c_double,
    host_api_specific_stream_info: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct TimeInfo {
    pub input_adc: c_double,
    pub current: c_double,
    pub output_dac: c_double,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PaStreamInfo {
    struct_version: c_int,
    input_latency: c_double,
    output_latency: c_double,
    sample_rate: c_double,
}

#[repr(C)]
struct PaAlsaStreamInfo {
    size: c_ulong,
    host_api_type: c_int,
    version: c_ulong,
    device_string: *const c_char,
}

/// Mirrors DJ's working declaration (PaWasapiStreamInfo, version 1).
#[repr(C)]
struct PaWasapiStreamInfo {
    size: c_ulong,
    host_api_type: c_int,
    version: c_ulong,
    flags: c_ulong,
    channel_mask: c_uint,
    host_processor_output: *mut c_void,
    host_processor_input: *mut c_void,
    thread_priority: c_int,
    stream_category: c_int,
    stream_option: c_int,
}

type PaCallback = unsafe extern "C" fn(*const c_void, *mut c_void, c_ulong, *const TimeInfo, c_ulong, *mut c_void) -> c_int;

macro_rules! api {
    ($($name:ident: fn($($arg:ty),*) -> $ret:ty;)*) => {
        #[allow(non_snake_case)]
        struct Api { $($name: unsafe extern "C" fn($($arg),*) -> $ret,)* _lib: Library }
        impl Api {
            unsafe fn load(lib: Library) -> Result<Api, libloading::Error> {
                unsafe { Ok(Api { $($name: *lib.get(concat!(stringify!($name), "\0").as_bytes())?,)* _lib: lib }) }
            }
        }
    };
}

api! {
    Pa_Initialize: fn() -> c_int;
    Pa_Terminate: fn() -> c_int;
    Pa_GetVersionText: fn() -> *const c_char;
    Pa_GetErrorText: fn(c_int) -> *const c_char;
    Pa_GetDeviceCount: fn() -> c_int;
    Pa_GetDeviceInfo: fn(c_int) -> *const PaDeviceInfo;
    Pa_GetDefaultInputDevice: fn() -> c_int;
    Pa_GetDefaultOutputDevice: fn() -> c_int;
    Pa_GetHostApiInfo: fn(c_int) -> *const PaHostApiInfo;
    Pa_HostApiTypeIdToHostApiIndex: fn(c_int) -> c_int;
    Pa_OpenStream: fn(*mut *mut c_void, *const PaStreamParameters, *const PaStreamParameters, c_double, c_ulong, c_ulong, PaCallback, *mut c_void) -> c_int;
    Pa_StartStream: fn(*mut c_void) -> c_int;
    Pa_StopStream: fn(*mut c_void) -> c_int;
    Pa_CloseStream: fn(*mut c_void) -> c_int;
    Pa_IsStreamActive: fn(*mut c_void) -> c_int;
    Pa_IsStreamStopped: fn(*mut c_void) -> c_int;
    Pa_GetStreamInfo: fn(*mut c_void) -> *const PaStreamInfo;
    Pa_GetStreamTime: fn(*mut c_void) -> c_double;
}

fn api() -> Result<&'static Api, String> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    let names: &[&str] = if cfg!(windows) {
        &["portaudio.dll"]
    } else if cfg!(target_os = "macos") {
        &["libportaudio.2.dylib", "libportaudio.dylib"]
    } else {
        &["libportaudio.so.2"]
    };
    API.get_or_init(|| {
        let mut last = String::new();
        for n in names {
            match unsafe { Library::new(*n).and_then(|l| Api::load(l)) } {
                Ok(a) => return Ok(a),
                Err(e) => last = format!("{n}: {e}"),
            }
        }
        Err(last)
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

fn check(code: c_int) -> Result<(), String> {
    if code >= 0 { Ok(()) } else { Err(format!("{} ({code})", text(unsafe { (api()?.Pa_GetErrorText)(code) }))) }
}

// ── Sinks by name (Linux) ──

const SINK_PLUGINS: [(&str, &str); 2] = [("pipewire", "NODE"), ("pulse", "DEVICE")];

/// "pipewire:NODE=<sink>" (or PulseAudio's); None without a plugin or for a name ALSA would split.
pub fn sink_pcm<'a>(sink: &str, device_names: impl IntoIterator<Item = &'a str>) -> Option<String> {
    if sink.is_empty() || sink.contains([',', '"', ' ', '\'']) {
        return None;
    }
    let names: Vec<_> = device_names.into_iter().collect();
    SINK_PLUGINS.iter().find(|(p, _)| names.contains(p)).map(|(p, a)| format!("{p}:{a}={sink}"))
}

pub fn is_sink_pcm(id: &str) -> bool {
    SINK_PLUGINS.iter().any(|(p, a)| id.starts_with(&format!("{p}:{a}=")))
}

// ── Devices ──

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    /// The name (with " (2)" for a second one of the same name): PortAudio's indexes change on every hot-plug.
    pub id: String,
    pub name: String,
    pub max_input_channels: usize,
    pub max_output_channels: usize,
    pub default_sample_rate_hz: f64,
    pub is_default_input: bool,
    pub is_default_output: bool,
    pub low_input_latency_sec: f64,
    pub low_output_latency_sec: f64,
    index: c_int,
    host_api: c_int,
}

pub type InputFn = Box<dyn FnMut(&[f32], usize, usize, &TimeInfo) + Send>;
pub type OutputFn = Box<dyn FnMut(&mut [f32], usize, usize, &TimeInfo) + Send>;

struct Inner {
    devices: Vec<DeviceInfo>,
    open_streams: usize,
}

/// Holds `Pa_Initialize` for its lifetime.
#[derive(Clone)]
pub struct Backend(Arc<Shared>);

struct Shared {
    api: &'static Api,
    /// Also the lock that keeps a refresh and an open apart.
    inner: Mutex<Inner>,
    watchdog: DeviceWatchdog,
}

impl Drop for Shared {
    fn drop(&mut self) {
        unsafe { (self.api.Pa_Terminate)() };
    }
}

impl Backend {
    pub fn new() -> Result<Self, String> {
        let api = api()?;
        check(unsafe { (api.Pa_Initialize)() })?;
        let devices = enumerate(api);
        Ok(Backend(Arc::new(Shared { api, inner: Mutex::new(Inner { devices, open_streams: 0 }), watchdog: DeviceWatchdog::new(START_TIMEOUT, STOP_TIMEOUT) })))
    }

    pub fn version(&self) -> String {
        text(unsafe { (self.0.api.Pa_GetVersionText)() })
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        self.0.inner.lock().unwrap().devices.clone()
    }

    /// Re-enumerates; false while a stream is open (PortAudio has to re-initialise).
    pub fn refresh_devices(&self) -> Result<bool, String> {
        let mut inner = self.0.inner.lock().unwrap();
        if inner.open_streams > 0 {
            return Ok(false);
        }
        unsafe { (self.0.api.Pa_Terminate)() };
        check(unsafe { (self.0.api.Pa_Initialize)() })?;
        inner.devices = enumerate(self.0.api);
        Ok(true)
    }

    pub fn find(&self, id: &str) -> Option<DeviceInfo> {
        let devices = self.devices();
        devices.iter().find(|d| d.id == id).cloned().or_else(|| {
            let plugin = devices.iter().find(|d| is_sink_pcm(id) && d.name == id[..id.find(':').unwrap()])?;
            Some(DeviceInfo { id: id.into(), name: id.into(), is_default_input: false, is_default_output: false, max_input_channels: 2, max_output_channels: 2, ..plugin.clone() })
        })
    }

    pub fn sink_output_id(&self, sink: &str) -> Option<String> {
        let devices = self.devices();
        if cfg!(target_os = "linux") { sink_pcm(sink, devices.iter().map(|d| d.name.as_str())) } else { None }
    }

    /// Up to `channels` inputs at the device's default rate.
    pub fn open_input(&self, id: &str, channels: usize, callback: InputFn) -> Result<Line, OpenError<String>> {
        self.open(id, move |b, dev| {
            let channels = channels.clamp(1, dev.max_input_channels.max(1));
            b.create(dev, dev.low_input_latency_sec, channels, true, Callback::Input(callback), 0)
        })
    }

    /// `channel_offset` selects the pair the callback should write on a multichannel interface.
    pub fn open_output(&self, id: &str, channel_offset: usize, callback: OutputFn) -> Result<Line, OpenError<String>> {
        self.open_output_buffered(id, channel_offset, 0.0, callback)
    }

    /// With at least `latency_sec` of buffer. On PipeWire the default (DJ's) starves for good while another program
    /// holds the graph at a long cycle; see RESULT.md.
    pub fn open_output_buffered(&self, id: &str, channel_offset: usize, latency_sec: f64, callback: OutputFn) -> Result<Line, OpenError<String>> {
        self.open(id, move |b, dev| {
            let channels = (channel_offset + 2).clamp(2, dev.max_output_channels.max(2));
            b.create(dev, dev.low_output_latency_sec.max(latency_sec), channels, false, Callback::Output(callback), OUTPUT_BLOCK_FRAMES)
        })
    }

    fn open(&self, id: &str, create: impl FnOnce(&Backend, &DeviceInfo) -> Result<Line, String> + Send + 'static) -> Result<Line, OpenError<String>> {
        let (me, name) = (self.clone(), id.to_string());
        self.0.watchdog.open(id, move || {
            let dev = me.find(&name).ok_or_else(|| format!("audio device not found: {name}"))?;
            let line = create(&me, &dev)?;
            // The call that can block in the driver; outside the lock.
            check(unsafe { (me.0.api.Pa_StartStream)(line.raw.0) }).map_err(|e| format!("{name}: {e}"))?;
            Ok(line)
        })
    }

    fn create(&self, dev: &DeviceInfo, latency: f64, channels: usize, input: bool, callback: Callback, block: usize) -> Result<Line, String> {
        let mut inner = self.0.inner.lock().unwrap();
        let api = self.0.api;
        let rate = dev.default_sample_rate_hz;
        let state = Box::into_raw(Box::new(State { channels, callback, failed: false, stats: Arc::new(Stats::default()) }));
        let stats = unsafe { (*state).stats.clone() };
        let mut p = PaStreamParameters { device: dev.index, channel_count: channels as c_int, sample_format: PA_FLOAT32, suggested_latency: latency, host_api_specific_stream_info: std::ptr::null_mut() };
        let mut raw = std::ptr::null_mut();
        let mut open = |p: &PaStreamParameters| {
            let (i, o) = if input { (p as *const _, std::ptr::null()) } else { (std::ptr::null(), p as *const _) };
            check(unsafe { (api.Pa_OpenStream)(&mut raw, i, o, rate, block as c_ulong, PA_CLIP_OFF, on_callback, state.cast()) })
        };

        let name = CString::new(dev.id.as_str()).map_err(|e| e.to_string())?;
        let mut alsa = PaAlsaStreamInfo { size: size_of::<PaAlsaStreamInfo>() as c_ulong, host_api_type: PA_ALSA, version: 1, device_string: name.as_ptr() };
        let mut exclusive = false;
        let mut result = Err(String::new());
        if is_sink_pcm(&dev.id) {
            p.device = PA_USE_HOST_API_SPECIFIC_DEVICE;
            p.host_api_specific_stream_info = (&raw mut alsa).cast();
        } else if input && cfg!(windows) && dev.host_api == wasapi_host_api(api) {
            // Shared mode mixes a stereo dongle down to the "Default Format" of the Sound settings, often mono: both
            // mics on both channels. Exclusive mode reads the device's own channels; refused → shared mode below.
            let mut wasapi = PaWasapiStreamInfo {
                size: size_of::<PaWasapiStreamInfo>() as c_ulong,
                host_api_type: PA_WASAPI,
                version: 1,
                flags: PA_WIN_WASAPI_EXCLUSIVE,
                channel_mask: 0,
                host_processor_output: std::ptr::null_mut(),
                host_processor_input: std::ptr::null_mut(),
                thread_priority: 0,
                stream_category: 0,
                stream_option: 0,
            };
            result = open(&PaStreamParameters { host_api_specific_stream_info: (&raw mut wasapi).cast(), suggested_latency: latency.max(EXCLUSIVE_INPUT_LATENCY_SEC), ..p });
            exclusive = result.is_ok();
        }
        if !exclusive {
            result = open(&p);
        }
        if let Err(e) = result {
            drop(unsafe { Box::from_raw(state) });
            return Err(format!("{}: {e}", dev.id));
        }
        inner.open_streams += 1;
        let info = unsafe { *(api.Pa_GetStreamInfo)(raw) };
        Ok(Line { backend: self.clone(), raw: Raw(raw), state: StatePtr(state), device: dev.id.clone(), channels, exclusive, stats, sample_rate_hz: info.sample_rate, latency_sec: if input { info.input_latency } else { info.output_latency } })
    }
}

fn wasapi_host_api(api: &Api) -> c_int {
    if cfg!(windows) { unsafe { (api.Pa_HostApiTypeIdToHostApiIndex)(PA_WASAPI) }.max(-1) } else { -1 }
}

/// The one host API whose devices are listed; -1 = all. Windows: WASAPI, as in DJ. Linux: ALSA. DJ ships a PortAudio
/// with ALSA only; a distribution's library may add PulseAudio (Fedora's does), which lists the speakers and mics a
/// second time and folds two dongles of the same model into one device.
fn listed_host_api(api: &Api) -> c_int {
    if cfg!(target_os = "linux") { unsafe { (api.Pa_HostApiTypeIdToHostApiIndex)(PA_ALSA) }.max(-1) } else { wasapi_host_api(api) }
}

fn enumerate(api: &Api) -> Vec<DeviceInfo> {
    let only = listed_host_api(api);
    let (mut def_in, mut def_out) = unsafe { ((api.Pa_GetDefaultInputDevice)(), (api.Pa_GetDefaultOutputDevice)()) };
    if only >= 0 {
        // The global defaults are the first host API's (Windows: MME).
        let h = unsafe { &*(api.Pa_GetHostApiInfo)(only) };
        (def_in, def_out) = (h.default_input_device, h.default_output_device);
    }
    let mut seen: HashMap<String, ()> = HashMap::new();
    let mut list = vec![];
    for i in 0..unsafe { (api.Pa_GetDeviceCount)() } {
        let d = unsafe { *(api.Pa_GetDeviceInfo)(i) };
        if only >= 0 && d.host_api != only {
            continue;
        }
        let name = text(d.name);
        let mut id = name.clone();
        let mut n = 2;
        while seen.contains_key(&id) {
            id = format!("{name} ({n})");
            n += 1;
        }
        seen.insert(id.clone(), ());
        list.push(DeviceInfo {
            id,
            name,
            max_input_channels: d.max_input_channels.max(0) as usize,
            max_output_channels: d.max_output_channels.max(0) as usize,
            default_sample_rate_hz: d.default_sample_rate,
            is_default_input: i == def_in,
            is_default_output: i == def_out,
            low_input_latency_sec: d.default_low_input_latency,
            low_output_latency_sec: d.default_low_output_latency,
            index: i,
            host_api: d.host_api,
        });
    }
    list
}

// ── Streams ──

enum Callback {
    Input(InputFn),
    Output(OutputFn),
}

/// Counted in the callback, read afterwards.
#[derive(Default)]
pub struct Stats {
    pub callbacks: AtomicU64,
    pub frames: AtomicU64,
    pub min_block: AtomicUsize,
    pub max_block: AtomicUsize,
    pub input_overflows: AtomicU32,
    pub input_underflows: AtomicU32,
    pub output_underflows: AtomicU32,
    pub output_overflows: AtomicU32,
    /// Longest time spent in our code, nanoseconds.
    pub longest_ns: AtomicU64,
    pub panicked: AtomicBool,
}

struct State {
    channels: usize,
    callback: Callback,
    failed: bool,
    stats: Arc<Stats>,
}

struct Raw(*mut c_void);
unsafe impl Send for Raw {}
unsafe impl Sync for Raw {}
struct StatePtr(*mut State);
unsafe impl Send for StatePtr {}
unsafe impl Sync for StatePtr {}

/// An open stream; dropping it stops and closes it (within the stop timeout).
pub struct Line {
    backend: Backend,
    raw: Raw,
    state: StatePtr,
    device: String,
    pub channels: usize,
    pub exclusive: bool,
    pub sample_rate_hz: f64,
    /// What the driver reports for this stream.
    pub latency_sec: f64,
    pub stats: Arc<Stats>,
}

impl Line {
    pub fn is_active(&self) -> bool {
        unsafe { (self.backend.0.api.Pa_IsStreamActive)(self.raw.0) == 1 }
    }
    /// The clock of [`TimeInfo`].
    pub fn time(&self) -> f64 {
        unsafe { (self.backend.0.api.Pa_GetStreamTime)(self.raw.0) }
    }
    pub fn device(&self) -> &str {
        &self.device
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        let b = self.backend.clone();
        let (raw, state) = (Raw(self.raw.0), StatePtr(self.state.0));
        self.backend.0.watchdog.stop(&self.device, move || {
            let (raw, state) = (raw, state);
            unsafe {
                if (b.0.api.Pa_IsStreamStopped)(raw.0) == 0 {
                    (b.0.api.Pa_StopStream)(raw.0);
                }
                (b.0.api.Pa_CloseStream)(raw.0);
                drop(Box::from_raw(state.0));
            }
            b.0.inner.lock().unwrap().open_streams -= 1;
        });
    }
}

unsafe extern "C" fn on_callback(input: *const c_void, output: *mut c_void, frames: c_ulong, time: *const TimeInfo, flags: c_ulong, user: *mut c_void) -> c_int {
    let state = unsafe { &mut *user.cast::<State>() };
    let started = Instant::now();
    let n = frames as usize;
    let s = &state.stats;
    s.callbacks.fetch_add(1, Relaxed);
    s.frames.fetch_add(n as u64, Relaxed);
    s.max_block.fetch_max(n, Relaxed);
    if n < s.min_block.load(Relaxed) || s.min_block.load(Relaxed) == 0 {
        s.min_block.store(n, Relaxed);
    }
    for (bit, counter) in [(1, &s.input_underflows), (2, &s.input_overflows), (4, &s.output_underflows), (8, &s.output_overflows)] {
        if flags as c_long & bit != 0 {
            counter.fetch_add(1, Relaxed);
        }
    }
    let time = if time.is_null() { TimeInfo::default() } else { unsafe { *time } };
    let samples = n * state.channels;
    if !output.is_null() {
        unsafe { std::slice::from_raw_parts_mut(output.cast::<f32>(), samples) }.fill(0.0);
    }
    if !state.failed {
        // A panic must not cross into the driver's thread: it costs this stream's sound, not the process.
        let channels = state.channels;
        let callback = &mut state.callback;
        let ok = catch_unwind(AssertUnwindSafe(|| {
            realtime(|| match callback {
                Callback::Input(f) if !input.is_null() => f(unsafe { std::slice::from_raw_parts(input.cast(), samples) }, n, channels, &time),
                Callback::Output(f) if !output.is_null() => f(unsafe { std::slice::from_raw_parts_mut(output.cast(), samples) }, n, channels, &time),
                _ => {}
            })
        }));
        if ok.is_err() {
            state.failed = true;
            s.panicked.store(true, Relaxed);
        }
    }
    s.longest_ns.fetch_max(started.elapsed().as_nanos() as u64, Relaxed);
    0
}
