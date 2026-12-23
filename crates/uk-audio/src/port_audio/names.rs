//! Names on Linux: a sound server's sinks, and ALSA's card numbers.

use std::collections::HashSet;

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
/// order of plugging in, so a saved mic would be gone after a restart. Also for ids in older settings ("… (hw:1,0) (2)").
pub fn stable_id(name: &str) -> String {
    let without_number = || {
        let (before, rest) = name.split_once(" (hw:")?;
        let (number, after) = rest.split_once(')')?;
        number.chars().all(|c| c.is_ascii_digit() || c == ',').then(|| format!("{before}{after}"))
    };
    without_number().unwrap_or_else(|| name.to_owned())
}

/// The ids of devices listed under these names: [`stable_id`], with " (2)" for a second one of the same name. `known`
/// (id, name) are those listed before: a device still under the same name keeps its id, also when its twin is gone.
pub fn number_twins(names: &[String], known: &[(&str, &str)]) -> Vec<String> {
    let mut taken = HashSet::new();
    let mut ids: Vec<Option<String>> = vec![];
    for name in names {
        let id = known.iter().find(|(id, n)| n == name && !taken.contains(*id)).map(|(id, _)| (*id).to_owned());
        taken.extend(id.clone());
        ids.push(id);
    }
    let of_new = |(id, name): (Option<String>, &String)| {
        id.unwrap_or_else(|| {
            let base = if cfg!(target_os = "linux") { stable_id(name) } else { name.clone() };
            let numbered = (2..).map(|n| format!("{base} ({n})"));
            let id = [base.clone()].into_iter().chain(numbered).find(|id| !taken.contains(id)).expect("numbers do not run out");
            taken.insert(id.clone());
            id
        })
    };
    ids.into_iter().zip(names).map(of_new).collect()
}
