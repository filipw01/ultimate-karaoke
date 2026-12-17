use std::collections::HashMap;
use std::env;
use std::ffi::{CString, c_int, c_ulong};
use std::ptr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::capture_cards::{self, hw_name, locate};
use super::ffi::{self, AlsaStreamInfo, PortAudio, StreamParameters, WasapiStreamInfo};
use super::names::{number_twins, plugin_of, sink_pcm, stable_id};
use super::stream::{Callback, Request, Stream};
use super::watchdog::DeviceWatchdog;
use crate::{AudioBackend, AudioDevice, AudioError, AudioLine, InputCallback, OutputCallback, OutputOptions};

/// Block size of outputs. On macOS PortAudio sets the device's IO buffer from it, and that buffer is per process: the
/// lowest latency made libmpv's song on the same device crackle. 512 is CoreAudio's own default (11 ms at 48 kHz).
pub const OUTPUT_BLOCK_FRAMES: usize = 512;

// A normal start takes milliseconds, a Bluetooth device about a second; a stop is quicker still.
const START_TIMEOUT: Duration = Duration::from_secs(4);
const STOP_TIMEOUT: Duration = Duration::from_secs(3);
/// Exclusive mode hands the device's period straight to the callback; 10 ms keeps a slow PC from dropping blocks.
const EXCLUSIVE_INPUT_LATENCY_SEC: f64 = 0.010;

/// What an output through the sound server is given at least, in blocks.
const LEAST_SINK_BLOCKS: f64 = 2.0;
const PIPEWIRE_CYCLE: &str = "PIPEWIRE_QUANTUM";
const SHORT_CYCLE: &str = "512/48000";
/// Covers PipeWire's longest usual cycle, 2048 frames.
const LONG_CYCLE_LATENCY_SEC: f64 = 0.05;

/// Asks PipeWire for cycles of 512 frames while a stream of this process plays (libmpv's too); nothing elsewhere, or
/// if the variable is set already. Another program's long cycle would otherwise stay, and a stream with a short buffer
/// would starve for as long as it does. Without this call every stream through the sound server gets 50 ms of buffer
/// instead: safe, but the singers hear themselves later.
///
/// # Safety
/// Changes the environment: call it first in `main`, before there is another thread.
pub unsafe fn use_short_pipewire_cycle() {
    if cfg!(target_os = "linux") && env::var_os(PIPEWIRE_CYCLE).is_none() {
        // SAFETY: the caller's promise.
        unsafe { env::set_var(PIPEWIRE_CYCLE, SHORT_CYCLE) };
    }
}

/// The buffer to ask for on an output through the sound server whose driver would like `low_sec`. PipeWire's plugin says
/// 8.7 ms, which is less than one block. DJ measured 29 % speed with that, so the singers were not heard. Two blocks keep
/// up with cycles of 512 and of 1024 frames; one does not with the longer ones (61 %).
pub fn sink_output_latency_sec(low_sec: f64, rate_hz: f64) -> f64 {
    low_sec.max(LEAST_SINK_BLOCKS * OUTPUT_BLOCK_FRAMES as f64 / rate_hz)
}

/// [`AudioBackend`] over PortAudio, initialised for as long as this or one of its streams exists.
///
/// Reading the device list again makes PortAudio start over, so it is refused while streams exist. Opening takes the
/// same lock: an index cannot change between finding a device and opening it. Starting and stopping happen
/// outside the lock and under a [`DeviceWatchdog`]: the driver can block there for good, and that must cost only that
/// device.
pub struct PortAudioBackend(Arc<Shared>);

pub(super) struct Shared {
    pub port_audio: &'static PortAudio,
    pub watchdog: DeviceWatchdog,
    /// Held while a stream is opened or the list is read again.
    open_streams: Mutex<usize>,
    /// Locked for a moment only, so the list can be shown while a driver holds the other one up.
    devices: Mutex<Vec<Device>>,
    /// Every input listed since the start, as it was listed last.
    seen: Mutex<Vec<Device>>,
}

#[derive(Clone)]
struct Device {
    info: AudioDevice,
    index: c_int,
    host_api: c_int,
    low_input_latency_sec: f64,
    low_output_latency_sec: f64,
    /// [`capture_cards`] had it under the same name when it was listed, so it can say when it is gone.
    is_watched: bool,
}

impl Shared {
    fn find(&self, device_id: &str) -> Option<Device> {
        find(&self.devices.lock().unwrap(), device_id)
    }

    fn last_seen(&self, device_id: &str) -> Option<Device> {
        self.find(device_id).or_else(|| find(&self.seen.lock().unwrap(), device_id))
    }

    /// The devices of a list just read, with their ids; remembers the inputs.
    fn remember(seen: &Mutex<Vec<Device>>, mut devices: Vec<Device>) -> Vec<Device> {
        let mut seen = seen.lock().unwrap();
        let names: Vec<String> = devices.iter().map(|d| d.info.name.clone()).collect();
        let ids = number_twins(&names, &names_of(&seen));
        let live = capture_cards::read().unwrap_or_default();
        for (device, id) in devices.iter_mut().zip(ids) {
            device.info.id = id;
            device.is_watched = live.contains(&device.info.name);
            if device.info.is_input() {
                seen.retain(|s| s.info.id != device.info.id);
                seen.push(device.clone());
            }
        }
        devices
    }

    /// Where the microphones are now that can be watched, by id.
    fn locate_inputs(&self) -> Option<HashMap<String, String>> {
        let live = capture_cards::read()?;
        let seen = self.seen.lock().unwrap();
        let watched: Vec<Device> = seen.iter().filter(|d| d.is_watched).cloned().collect();
        Some(locate(&names_of(&watched), &live).into_iter().map(|(id, name)| (id.to_owned(), name)).collect())
    }

    /// To open a microphone: as it is listed, or under the card number it has now.
    fn find_input(&self, device_id: &str) -> Option<Device> {
        let listed = self.find(device_id);
        let Some(mut device) = self.last_seen(device_id).filter(|d| d.is_watched) else {
            return listed;
        };
        let Some(mut live) = self.locate_inputs() else {
            return listed;
        };
        let name = live.remove(&device.info.id)?;
        if listed.is_none_or(|listed| listed.info.name != name) {
            device.index = ffi::USE_HOST_API_SPECIFIC_DEVICE;
            device.info.name = name;
        }
        Some(device)
    }

    pub fn stream_closed(&self) {
        *self.open_streams.lock().unwrap() -= 1;
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: every stream holds an `Arc` to this, so none is left.
        unsafe { (self.port_audio.terminate)() };
    }
}

impl PortAudioBackend {
    pub fn new() -> Result<Self, AudioError> {
        let port_audio = PortAudio::get()?;
        let seen = Mutex::default();
        let devices = Shared::remember(&seen, initialize(port_audio)?);
        // SAFETY: a constant string.
        let version = ffi::text(unsafe { (port_audio.version_text)() });
        log::info!("{version}: {} devices", devices.len());
        Ok(Self(Arc::new(Shared {
            port_audio,
            watchdog: DeviceWatchdog::new(START_TIMEOUT, STOP_TIMEOUT),
            open_streams: Mutex::new(0),
            devices: Mutex::new(devices),
            seen,
        })))
    }

    fn open(
        &self,
        device_id: &str,
        find: fn(&Shared, &str) -> Option<Device>,
        callback: Callback,
        create: impl FnOnce(&Arc<Shared>, &Device, Callback) -> Result<Stream, AudioError> + Send + 'static,
    ) -> Result<Box<dyn AudioLine>, AudioError> {
        let (shared, id) = (self.0.clone(), device_id.to_owned());
        self.0.watchdog.open(device_id, move || {
            let stream = {
                let mut open_streams = shared.open_streams.lock().unwrap();
                let device = find(&shared, &id).ok_or_else(|| AudioError::missing(&id))?;
                let stream = create(&shared, &device, callback)?;
                *open_streams += 1;
                stream
            };
            // Refused: the stream is dropped, which closes it.
            stream.start()?;
            Ok(Box::new(stream) as Box<dyn AudioLine>)
        })
    }
}

impl AudioBackend for PortAudioBackend {
    fn devices(&self) -> Vec<AudioDevice> {
        self.0.devices.lock().unwrap().iter().map(|d| d.info.clone()).collect()
    }

    fn refresh_devices(&self) -> bool {
        let open_streams = self.0.open_streams.lock().unwrap();
        if *open_streams > 0 {
            return false;
        }
        // SAFETY: no stream exists, and none can be opened while the lock is held.
        unsafe { (self.0.port_audio.terminate)() };
        let devices = initialize(self.0.port_audio).unwrap_or_else(|e| {
            log::error!("PortAudio does not start again: {e}");
            vec![]
        });
        let devices = Shared::remember(&self.0.seen, devices);
        *self.0.devices.lock().unwrap() = devices;
        true
    }

    fn live_inputs(&self) -> Option<Vec<AudioDevice>> {
        let live = self.0.locate_inputs()?;
        // What cannot be watched is there as long as it is listed.
        let devices = self.0.devices.lock().unwrap();
        let others = devices.iter().filter(|d| d.info.is_input() && !d.is_watched).map(|d| d.info.clone());
        let seen = self.0.seen.lock().unwrap();
        let watched = seen.iter().filter(|d| d.is_watched && live.contains_key(&d.info.id)).map(|d| d.info.clone());
        Some(others.chain(watched).collect())
    }

    fn last_seen(&self, device_id: &str) -> Option<AudioDevice> {
        self.0.last_seen(device_id).map(|d| d.info)
    }

    fn find(&self, device_id: &str) -> Option<AudioDevice> {
        self.0.find(device_id).map(|d| d.info)
    }

    fn sink_output_id(&self, sink_name: &str) -> Option<String> {
        let devices = self.0.devices.lock().unwrap();
        if cfg!(target_os = "linux") { sink_pcm(sink_name, devices.iter().map(|d| d.info.name.as_str())) } else { None }
    }

    fn open_input(&self, device_id: &str, channels: usize, callback: InputCallback) -> Result<Box<dyn AudioLine>, AudioError> {
        self.open(device_id, Shared::find_input, Callback::Input(callback), move |shared, device, callback| {
            let channels = channels.clamp(1, device.info.max_input_channels.max(1));
            let mut wasapi = exclusive_mode();
            let pcm = device.alsa_name().map(AlsaName::new).transpose()?;
            let shared_mode = Request {
                parameters: device.parameters(
                    channels,
                    device.low_input_latency_sec.max(device.least_latency_sec()),
                    pcm.as_ref(),
                ),
                sample_rate_hz: device.info.default_sample_rate_hz,
                block_frames: 0,
            };
            // Windows' shared mode mixes a stereo device down to the "Default Format" of its sound settings, often mono
            // for USB mics: a SingStar dongle then has both mics on both channels. Exclusive mode reads the device's own
            // channels. Refused (held by another app, turned off in the settings), it is shared mode after all.
            let exclusive = (cfg!(windows) && device.host_api == host_api(shared.port_audio, ffi::WASAPI)).then(|| Request {
                parameters: StreamParameters {
                    suggested_latency: device.low_input_latency_sec.max(EXCLUSIVE_INPUT_LATENCY_SEC),
                    host_api_specific_stream_info: (&raw mut wasapi).cast(),
                    ..shared_mode.parameters
                },
                ..shared_mode
            });
            let has_exclusive = exclusive.is_some();
            let requests: Vec<Request> = exclusive.into_iter().chain([shared_mode]).collect();
            let (stream, accepted) = Stream::open(shared.clone(), &device.info.id, callback, &requests)?;
            let mode = match (has_exclusive, accepted) {
                (false, _) => "",
                (true, 0) => ", exclusive",
                (true, _) => ", shared because exclusive was refused: a stereo mic may arrive as mono",
            };
            log::info!("Input opened: {} ({channels} ch @ {} Hz{mode})", device.info.id, stream.sample_rate_hz());
            Ok(stream)
        })
    }

    fn open_output(
        &self,
        device_id: &str,
        options: OutputOptions,
        callback: OutputCallback,
    ) -> Result<Box<dyn AudioLine>, AudioError> {
        self.open(device_id, Shared::find, Callback::Output(callback), move |shared, device, callback| {
            let channels = (options.channel_offset + 2).clamp(2, device.info.max_output_channels.max(2));
            let sample_rate_hz = options.sample_rate_hz.unwrap_or(device.info.default_sample_rate_hz);
            let low = device.low_output_latency_sec.max(device.least_latency_sec());
            let low = if device.is_through_sound_server() { sink_output_latency_sec(low, sample_rate_hz) } else { low };
            let pcm = device.alsa_name().map(AlsaName::new).transpose()?;
            let request = Request {
                parameters: device.parameters(channels, low.max(options.min_latency_sec), pcm.as_ref()),
                sample_rate_hz,
                block_frames: OUTPUT_BLOCK_FRAMES,
            };
            let (stream, _) = Stream::open(shared.clone(), &device.info.id, callback, &[request])?;
            let (from, rate, latency_ms) = (options.channel_offset + 1, stream.sample_rate_hz(), stream.latency_sec() * 1e3);
            log::info!(
                "Output opened: {} (ch {from}-{} of {channels} @ {rate} Hz, {latency_ms:.0} ms)",
                device.info.id,
                from + 1
            );
            Ok(stream)
        })
    }
}

impl Device {
    /// What it takes to survive PipeWire's long cycles, unless it was asked for our short ones. A sound card opened
    /// directly is not affected.
    fn least_latency_sec(&self) -> f64 {
        if self.is_through_sound_server() && env::var_os(PIPEWIRE_CYCLE).is_none_or(|cycle| cycle != SHORT_CYCLE) {
            LONG_CYCLE_LATENCY_SEC
        } else {
            0.0
        }
    }

    fn is_through_sound_server(&self) -> bool {
        cfg!(target_os = "linux") && !self.info.name.contains("(hw:")
    }

    /// If it has to be opened by its ALSA name because it is not in PortAudio's list.
    fn alsa_name(&self) -> Option<&str> {
        if self.index == ffi::USE_HOST_API_SPECIFIC_DEVICE {
            return hw_name(&self.info.name);
        }
        plugin_of(&self.info.id).map(|_| self.info.id.as_str())
    }

    fn parameters(&self, channels: usize, latency_sec: f64, pcm: Option<&AlsaName>) -> StreamParameters {
        StreamParameters {
            device: if pcm.is_some() { ffi::USE_HOST_API_SPECIFIC_DEVICE } else { self.index },
            channel_count: channels as c_int,
            sample_format: ffi::FLOAT32,
            suggested_latency: latency_sec,
            host_api_specific_stream_info: pcm.map_or(ptr::null_mut(), |pcm| (&raw const *pcm.info).cast_mut().cast()),
        }
    }
}

/// Tells PortAudio to open an ALSA name that is not in its list. Has to outlive `Pa_OpenStream`.
struct AlsaName {
    info: Box<AlsaStreamInfo>,
    _device_string: CString,
}

impl AlsaName {
    fn new(name: &str) -> Result<Self, AudioError> {
        let name = CString::new(name).map_err(|_| AudioError::missing(name))?;
        let info = AlsaStreamInfo {
            size: size_of::<AlsaStreamInfo>() as c_ulong,
            host_api_type: ffi::ALSA,
            version: 1,
            device_string: name.as_ptr(),
        };
        Ok(Self { info: Box::new(info), _device_string: name })
    }
}

fn names_of(devices: &[Device]) -> Vec<(&str, &str)> {
    devices.iter().map(|d| (d.info.id.as_str(), d.info.name.as_str())).collect()
}

fn exclusive_mode() -> WasapiStreamInfo {
    WasapiStreamInfo {
        size: size_of::<WasapiStreamInfo>() as c_ulong,
        host_api_type: ffi::WASAPI,
        version: 1,
        flags: ffi::WASAPI_EXCLUSIVE,
        channel_mask: 0,
        host_processor_output: ptr::null_mut(),
        host_processor_input: ptr::null_mut(),
        thread_priority: 0,
        stream_category: 0,
        stream_option: 0,
    }
}

/// By id, by full name, as an id that DJ saved, or as a sink ([`sink_pcm`]) if its plugin is there.
fn find(devices: &[Device], device_id: &str) -> Option<Device> {
    let by = |matches: &dyn Fn(&AudioDevice) -> bool| devices.iter().find(|d| matches(&d.info)).cloned();
    let stable = stable_id(device_id);
    by(&|d| d.id == device_id).or_else(|| by(&|d| d.name == device_id)).or_else(|| by(&|d| d.id == stable)).or_else(|| {
        let plugin = plugin_of(device_id)?;
        let device = by(&|d| d.name == plugin)?;
        let (id, name) = (device_id.to_owned(), device_id.to_owned());
        let info = AudioDevice {
            id,
            name,
            // The name may as well be a source's.
            max_input_channels: 2,
            max_output_channels: 2,
            is_default_input: false,
            is_default_output: false,
            ..device.info
        };
        Some(Device { info, ..device })
    })
}

/// The index of a host API, if this PortAudio has it.
fn host_api(pa: &PortAudio, type_id: c_int) -> c_int {
    // SAFETY: PortAudio is initialised.
    unsafe { (pa.host_api_index)(type_id) }.max(-1)
}

fn initialize(pa: &PortAudio) -> Result<Vec<Device>, AudioError> {
    // SAFETY: balanced by `Pa_Terminate` in `refresh_devices` and `Shared::drop`.
    pa.check(unsafe { (pa.initialize)() })?;
    Ok(list_devices(pa))
}

/// Windows lists every device once per host API (MME, DirectSound, WASAPI, WDM-KS): only WASAPI's are kept, which have
/// full names, the ones libmpv and the sound settings show, and the lowest latency. Linux: only ALSA's, because a
/// distribution's PortAudio may have PulseAudio too, which lists everything a second time and makes one device of two
/// dongles of the same model. The ids are missing: [`Shared::remember`].
fn list_devices(pa: &PortAudio) -> Vec<Device> {
    let only = if cfg!(windows) {
        host_api(pa, ffi::WASAPI)
    } else if cfg!(target_os = "linux") {
        host_api(pa, ffi::ALSA)
    } else {
        -1
    };
    // SAFETY: PortAudio is initialised, `only` and the device indexes come from it.
    let (default_input, default_output, count) = unsafe {
        let count = (pa.device_count)();
        if only >= 0 {
            // The global defaults are the first host API's.
            let info = &*(pa.host_api_info)(only);
            (info.default_input_device, info.default_output_device, count)
        } else {
            ((pa.default_input_device)(), (pa.default_output_device)(), count)
        }
    };

    let mut devices = vec![];
    for index in 0..count {
        // SAFETY: as above.
        let device = unsafe { *(pa.device_info)(index) };
        if only >= 0 && device.host_api != only {
            continue;
        }
        let name = ffi::text(device.name);
        devices.push(Device {
            info: AudioDevice {
                id: String::new(),
                name,
                max_input_channels: device.max_input_channels.max(0) as usize,
                max_output_channels: device.max_output_channels.max(0) as usize,
                default_sample_rate_hz: device.default_sample_rate,
                is_default_input: index == default_input,
                is_default_output: index == default_output,
            },
            index,
            host_api: device.host_api,
            low_input_latency_sec: device.default_low_input_latency,
            low_output_latency_sec: device.default_low_output_latency,
            is_watched: false,
        });
    }
    devices
}
