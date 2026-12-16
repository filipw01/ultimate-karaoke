//! Which of mpv's outputs to offer, ported from `MpvPlayer.Offered` with its tests.

const LINUX_ROUTES: [&str; 3] = ["pulse", "pipewire", "alsa"];

/// The same speakers a second time through another audio API.
fn is_second_route(id: &str) -> bool {
    id.starts_with("avfoundation/") || ["openal", "sdl", "jack"].iter().any(|a| id == *a || id.strip_prefix(a).is_some_and(|r| r.starts_with('/')))
}

pub fn offered<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let all: Vec<&str> = ids.into_iter().filter(|id| !is_second_route(id)).collect();
    let Some(route) = LINUX_ROUTES.into_iter().find(|r| all.iter().any(|id| id.split_once('/').is_some_and(|(a, _)| a == *r))) else { return all };
    all.into_iter().filter(|id| match id.split_once('/') {
        None => !LINUX_ROUTES.contains(id),
        Some((api, rest)) => !LINUX_ROUTES.contains(&api) || (api == route && (api != "alsa" || rest.starts_with("sysdefault:") || rest.starts_with("hdmi:"))),
    }).collect()
}

/// The sound server's sink behind an output.
pub fn sink(id: &str) -> Option<&str> {
    ["pulse/", "pipewire/"].iter().find_map(|r| id.strip_prefix(r)).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    const MINT: [&str; 18] = ["auto", "pipewire", "pipewire/alsa_output.pci-0000_00_1b.0.analog-stereo", "pipewire/alsa_output.usb-H340-00.analog-stereo",
        "pulse/alsa_output.pci-0000_00_1b.0.analog-stereo", "pulse/alsa_output.usb-H340-00.analog-stereo", "alsa", "alsa/pipewire", "alsa/plughw:CARD=PCH,DEV=0",
        "alsa/sysdefault:CARD=PCH", "alsa/front:CARD=PCH,DEV=0", "alsa/surround51:CARD=PCH,DEV=0", "alsa/dmix:CARD=PCH,DEV=0", "alsa/hdmi:CARD=HDMI,DEV=0",
        "alsa/sysdefault:CARD=H340", "alsa/iec958:CARD=H340,DEV=0", "jack", "sdl"];

    #[test]
    fn second_routes_are_left_out() {
        for (id, out) in [("openal", true), ("wasapi/{3ed2a6a1}", false), ("avfoundation/BuiltInSpeakerDevice", true), ("coreaudio/BuiltInSpeakerDevice", false),
            ("pulse/x", false), ("pipewire/x", false), ("jack", true), ("auto", false)] {
            assert_eq!(is_second_route(id), out, "{id}");
        }
    }
    #[test]
    fn linux_each_speaker_once() {
        assert_eq!(offered(MINT), ["auto", "pulse/alsa_output.pci-0000_00_1b.0.analog-stereo", "pulse/alsa_output.usb-H340-00.analog-stereo"]);
        assert_eq!(offered(MINT.into_iter().filter(|i| !i.starts_with("pulse/"))), ["auto", "pipewire/alsa_output.pci-0000_00_1b.0.analog-stereo", "pipewire/alsa_output.usb-H340-00.analog-stereo"]);
        assert_eq!(offered(MINT.into_iter().filter(|i| !i.starts_with("pulse/") && !i.starts_with("pipewire/"))), ["auto", "alsa/sysdefault:CARD=PCH", "alsa/hdmi:CARD=HDMI,DEV=0", "alsa/sysdefault:CARD=H340"]);
    }
    #[test]
    fn windows_and_mac_unchanged() {
        assert_eq!(offered(["auto", "wasapi/{3}", "openal", "coreaudio/B", "avfoundation/B"]), ["auto", "wasapi/{3}", "coreaudio/B"]);
    }
    #[test]
    fn sink_names() {
        for (id, s) in [("pulse/a.b", Some("a.b")), ("pipewire/c", Some("c")), ("alsa/sysdefault:CARD=H", None), ("pulse", None), ("auto", None)] {
            assert_eq!(sink(id), s);
        }
    }
}
