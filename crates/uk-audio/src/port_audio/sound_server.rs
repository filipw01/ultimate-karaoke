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

/// Forbids PipeWire to give a stream of this process another device when the one it asked for is not there. Otherwise
/// a microphone that is gone is replaced by the default one without a word, and the wrong singer is scored. Streams that
/// ask for no device still follow the default. Such a stream waits in silence ("linger"): PipeWire would end it otherwise,
/// and a PortAudio built with assertions (Fedora's) then ends the program.
///
/// # Safety
/// Changes the environment: call it before there is another thread. [`use_short_pipewire_cycle`](super::use_short_pipewire_cycle)
/// does it too.
pub unsafe fn stay_on_the_chosen_device() {
    if cfg!(target_os = "linux") && env::var_os(ALSA_PLUGIN_SETTINGS).is_none() {
        // SAFETY: the caller's promise.
        unsafe { env::set_var(ALSA_PLUGIN_SETTINGS, "{ node.dont-fallback = true node.linger = true }") };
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
