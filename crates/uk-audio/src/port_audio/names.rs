//! Names on Linux: a sound server's sinks, and ALSA's card numbers.

/// PortAudio talks to ALSA only, where PipeWire or PulseAudio is one device that plays on the default speaker. Their
/// ALSA plugins take a sink as an argument; such a name is opened directly, so the mic monitor plays on the speaker the
/// song plays on.
const SINK_PLUGINS: [(&str, &str); 2] = [("pipewire", "NODE"), ("pulse", "DEVICE")];

/// "pipewire:NODE=&lt;sink&gt;" (or PulseAudio's), with the first plugin listed; `None` without one, or for a name
/// ALSA would split.
pub fn sink_pcm<'a>(sink_name: &str, device_names: impl IntoIterator<Item = &'a str>) -> Option<String> {
    if sink_name.is_empty() || sink_name.contains([',', '"', ' ', '\'']) {
        return None;
    }
    let names: Vec<&str> = device_names.into_iter().collect();
    let (plugin, argument) = SINK_PLUGINS.iter().find(|(plugin, _)| names.contains(plugin))?;
    Some(format!("{plugin}:{argument}={sink_name}"))
}

/// The plugin's name if `device_id` was made by [`sink_pcm`].
pub(super) fn plugin_of(device_id: &str) -> Option<&'static str> {
    let of = |(plugin, argument): &(&'static str, &str)| {
        device_id.strip_prefix(plugin)?.strip_prefix(':')?.strip_prefix(argument)?.strip_prefix('=').map(|_| *plugin)
    };
    SINK_PLUGINS.iter().find_map(of)
}

pub fn is_sink_pcm(device_id: &str) -> bool {
    plugin_of(device_id).is_some()
}

/// Without ALSA's card and device number: "Mic: USB Audio (hw:4,0)" → "Mic: USB Audio". The number changes with the
/// order of plugging in, so a saved mic would be gone after a restart. Also for ids DJ saved ("… (hw:1,0) (2)").
pub fn stable_id(name: &str) -> String {
    let without_number = || {
        let (before, rest) = name.split_once(" (hw:")?;
        let (number, after) = rest.split_once(')')?;
        number.chars().all(|c| c.is_ascii_digit() || c == ',').then(|| format!("{before}{after}"))
    };
    without_number().unwrap_or_else(|| name.to_owned())
}
