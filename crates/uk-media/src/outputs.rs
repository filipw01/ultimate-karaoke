//! The audio outputs worth offering, out of the many names mpv has for each speaker.

#[cfg(target_os = "linux")]
use std::{
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use uk_core::playback::output_presence::SYSTEM_DEFAULT;
use uk_core::timing::OutputKind;

use crate::types::OutputDevice;

/// The same speakers a second time through another audio API: OpenAL's default (Windows, macOS), AVFoundation next to
/// CoreAudio (macOS), JACK's default (Linux, a server a DJ does not run). Only the native route is offered.
pub fn is_second_route(id: &str) -> bool {
    matches!(api(id), "openal" | "sdl" | "jack") || id.starts_with("avfoundation/")
}

/// In order of preference. PipeWire before PulseAudio, unlike Ultrastar DJ: through `pulse` mpv gets the time in coarse
/// steps and hands out frames unevenly; a third of a 60 frames/s video was never shown (`spikes/s1-video-layer`).
const LINUX_ROUTES: [&str; 3] = ["pipewire", "pulse", "alsa"];

fn api(id: &str) -> &str {
    id.split_once('/').map_or(id, |(api, _)| api)
}

/// The ids worth offering, in mpv's order. Linux: mpv reaches each speaker through PipeWire, PulseAudio and a dozen ALSA
/// names (sysdefault, front, surround51, dmix …). One route is kept, and its own default left out ("auto" is the same).
/// ALSA's names only without a sound server (they go around it and hold the card): each card's default and HDMI.
pub fn offered<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let all: Vec<&str> = ids.into_iter().filter(|id| !is_second_route(id)).collect();
    let is_device_of = |id: &str, route: &str| api(id) == route && id.len() > route.len();
    let Some(route) = LINUX_ROUTES.into_iter().find(|route| all.iter().any(|id| is_device_of(id, route))) else {
        return all;
    };
    all.into_iter()
        .filter(|id| {
            !LINUX_ROUTES.contains(&api(id))
                || is_device_of(id, route) && (route != "alsa" || id.contains("/sysdefault:") || id.contains("/hdmi:"))
        })
        .collect()
}

/// The PipeWire / PulseAudio sink behind an output (`pipewire/alsa_output.usb-…` → `alsa_output.usb-…`).
pub fn sound_server_sink(id: &str) -> Option<&str> {
    id.strip_prefix("pulse/").or(id.strip_prefix("pipewire/")).filter(|sink| !sink.is_empty())
}

/// A saved output among the offered ones. The same sink through the other sound server API counts: settings of Ultrastar
/// DJ say `pulse/…`.
pub fn find_saved<'a>(saved: &str, offered: &'a [OutputDevice]) -> Option<&'a OutputDevice> {
    offered.iter().find(|d| d.id == saved).or_else(|| {
        let sink = sound_server_sink(saved)?;
        offered.iter().find(|d| sound_server_sink(&d.id) == Some(sink))
    })
}

/// The kind of speaker behind an mpv id, for the latency estimate of a speaker nobody measured. Windows keeps it in the
/// registry (the bus that found the device, its form factor), macOS gives a Bluetooth device its address as id, and the
/// Linux sound servers name a sink after its bus.
pub fn classify(id: &str, windows_enumerator: Option<&str>, windows_form_factor: Option<u32>) -> OutputKind {
    /// `EndpointFormFactor.DigitalAudioDisplayDevice` (mmdeviceapi.h).
    const DIGITAL_AUDIO_DISPLAY_DEVICE: u32 = 9;
    if let Some(enumerator) = windows_enumerator {
        // BTHENUM (A2DP), BTHHFENUM (hands-free), BTHLEDEVICE (LE audio).
        return if enumerator.to_ascii_uppercase().starts_with("BTH") {
            OutputKind::Bluetooth
        } else if windows_form_factor == Some(DIGITAL_AUDIO_DISPLAY_DEVICE) {
            OutputKind::Display
        } else {
            OutputKind::Other
        };
    }
    if let Some(uid) = id.strip_prefix("coreaudio/") {
        return if starts_with_address(uid) { OutputKind::Bluetooth } else { OutputKind::Other };
    }
    let id = id.to_ascii_lowercase();
    if id.contains("bluez") {
        OutputKind::Bluetooth
    } else if id.contains("hdmi") {
        OutputKind::Display
    } else {
        OutputKind::Other
    }
}

/// `F8-4E-17-5A-0B-21…`
fn starts_with_address(uid: &str) -> bool {
    let b = uid.as_bytes();
    b.len() >= 17 && (0..17).all(|i| if i % 3 == 2 { b[i] == b'-' } else { b[i].is_ascii_hexdigit() })
}

/// mpv's `audio-device-list` (JSON) as outputs to offer. The first is always the system default.
pub(crate) fn from_mpv(json: &str) -> Vec<OutputDevice> {
    let list: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    let mut named: Vec<(&str, &str)> = vec![];
    for entry in &list {
        let id = entry["name"].as_str().unwrap_or_default();
        if !named.iter().any(|(known, _)| *known == id) {
            named.push((id, entry["description"].as_str().unwrap_or(id)));
        }
    }
    let mut devices: Vec<OutputDevice> = offered(named.iter().map(|(id, _)| *id))
        .into_iter()
        .filter(|id| *id != SYSTEM_DEFAULT)
        .map(|id| OutputDevice {
            id: id.into(),
            name: named.iter().find(|(known, _)| *known == id).map_or(id, |(_, name)| *name).into(),
            kind: kind_of(id),
        })
        .collect();
    devices.insert(0, OutputDevice::system_default());
    devices
}

#[cfg(windows)]
fn kind_of(id: &str) -> OutputKind {
    let (enumerator, form_factor) = crate::windows::endpoint_of(id);
    classify(id, enumerator.as_deref(), form_factor)
}

#[cfg(not(windows))]
fn kind_of(id: &str) -> OutputKind {
    classify(id, None, None)
}

/// The output the system plays its default on right now, among the offered ones. Linux: the sound server is asked with
/// `pactl` (it comes with both servers). Windows: the default for music and video. macOS: `None`, and the caller uses
/// PortAudio's default by name.
pub fn system_default_output(offered: &[OutputDevice]) -> Option<&OutputDevice> {
    #[cfg(windows)]
    return crate::windows::default_output().and_then(|id| offered.iter().find(|d| d.id.eq_ignore_ascii_case(&id)));
    #[cfg(target_os = "linux")]
    return linux_default(offered);
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = offered;
        None
    }
}

#[cfg(target_os = "linux")]
fn linux_default(offered: &[OutputDevice]) -> Option<&OutputDevice> {
    let mut pactl = Command::new("pactl")
        .arg("get-default-sink")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    while pactl.try_wait().ok()?.is_none() {
        if start.elapsed() > Duration::from_secs(1) {
            let _ = pactl.kill();
            let _ = pactl.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let answer = pactl.wait_with_output().ok().filter(|o| o.status.success())?;
    let sink = String::from_utf8(answer.stdout).ok()?;
    offered.iter().find(|d| sound_server_sink(&d.id) == Some(sink.trim()))
}
