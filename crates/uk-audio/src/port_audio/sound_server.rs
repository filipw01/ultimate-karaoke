//! Linux: microphones as the sound server has them. A sound card can be opened by one program; the others get it from PipeWire
//! or PulseAudio, if that is the one. Some systems never let the server close a microphone again (Bazzite:
//! `session.suspend-timeout-seconds = 0`), so one look by a browser is enough to keep it from us until the next start.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;
use std::{env, thread};

const ALSA_PLUGIN_SETTINGS: &str = "PIPEWIRE_ALSA";

/// A microphone on a sound card, as the server names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    pub card: u32,
    pub device: u32,
    pub channels: usize,
}

/// What every stream of this process asks PipeWire for: stay on the device it was opened on. `dont-reconnect`: the session
/// manager never moves it. It otherwise moves a stream that was opened on the default output whenever another output
/// becomes the default, while the app believes it plays on the one chosen (measured with WirePlumber 0.5: an HDMI screen
/// that comes back took the song along). `dont-fallback`: a stream whose device is gone gets no other one; a microphone
/// would be replaced by the default one without a word, and the wrong singer scored. `linger`: such a stream waits in
/// silence, and plays again when its device is back. PipeWire would end it otherwise, mpv would stop the song, and a
/// PortAudio built with assertions (Fedora's) would end the program. Where the sound goes meanwhile is the app's to
/// decide: it looks at the speakers and moves the stream itself. A stream that asks for no device still falls back when
/// its device goes, but no longer follows a new default.
pub const STAY_ON_THE_DEVICE: &str = "{ node.dont-reconnect = true node.dont-fallback = true node.linger = true }";
/// The settings of every PipeWire stream of the process: libmpv's, and also those of PipeWire's ALSA plugin.
const STREAM_SETTINGS: &str = "PIPEWIRE_PROPS";

/// Pins every stream of this process to its device, see [`STAY_ON_THE_DEVICE`]: PortAudio's through PipeWire's ALSA plugin
/// and libmpv's. A variable that is set already is left as it is.
///
/// # Safety
/// Changes the environment: call it before there is another thread. [`use_short_pipewire_cycle`](super::use_short_pipewire_cycle)
/// does it too.
pub unsafe fn stay_on_the_chosen_device() {
    if !cfg!(target_os = "linux") {
        return;
    }
    for variable in [ALSA_PLUGIN_SETTINGS, STREAM_SETTINGS] {
        if env::var_os(variable).is_none() {
            // SAFETY: the caller's promise.
            unsafe { env::set_var(variable, STAY_ON_THE_DEVICE) };
        }
    }
}

/// Whether these settings of PipeWire's ALSA plugin make a stream stay on its device, and alive.
pub fn has_to_stay(settings: Option<&str>) -> bool {
    let is_on = |name: &str| {
        let rest = settings?.split_once(name)?.1;
        Some(rest.trim_start_matches(['"', ' ', '=', ':']).starts_with("true"))
    };
    ["node.dont-fallback", "node.linger"].into_iter().all(|name| is_on(name) == Some(true))
}

/// A program that shares what it has open.
pub fn is_sound_server(program: &str) -> bool {
    program == "pipewire" || program == "pulseaudio"
}

/// As it is written.
pub(super) fn name_of(server: &str) -> String {
    if server == "pipewire" { "PipeWire".into() } else { "PulseAudio".into() }
}

/// The microphones on sound cards, from `LC_ALL=C pactl list sources`.
pub fn sources(pactl: &str) -> Vec<Source> {
    let of = |block: &str| {
        let value = |key: &str| block.lines().find_map(|l| l.trim().strip_prefix(key)).map(str::trim);
        let property = |key: &str| value(key)?.strip_prefix('=')?.trim().trim_matches('"').parse().ok();
        let is_microphone = value("Monitor of Sink:").is_none_or(|sink| sink == "n/a");
        let channels = value("Sample Specification:")?.split(' ').find_map(|word| word.strip_suffix("ch")?.parse().ok())?;
        let source = Source {
            name: value("Name:")?.to_owned(),
            card: property("alsa.card ")?,
            device: property("alsa.device ")?,
            channels,
        };
        is_microphone.then_some(source)
    };
    pactl.split("Source #").filter_map(of).collect()
}

/// Asks the server; `pactl` comes with both. `None`: there is none, or it does not answer within a second. Also `None` while
/// a stream could end up on another microphone.
pub(super) fn ask() -> Option<Vec<Source>> {
    if !cfg!(target_os = "linux") || !has_to_stay(env::var(ALSA_PLUGIN_SETTINGS).ok().as_deref()) {
        return None;
    }
    let mut command = Command::new("pactl");
    command.args(["list", "sources"]).env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut pactl = command.spawn().ok()?;
    let mut output = pactl.stdout.take()?;
    let (sender, answer) = channel();
    thread::spawn(move || {
        let mut text = String::new();
        let _ = output.read_to_string(&mut text);
        let _ = sender.send(text);
    });
    let answer = answer.recv_timeout(Duration::from_secs(1)).ok();
    // It has ended by itself if it answered.
    let _ = pactl.kill();
    let _ = pactl.wait();
    answer.map(|text| sources(&text))
}
