use uk_core::timing::OutputKind;
use uk_media::OutputDevice;
use uk_media::outputs::{find_saved, is_second_route, offered, sound_server_sink};

#[test]
fn second_routes_are_left_out() {
    for (id, left_out) in [
        // Windows: mpv's list ends with OpenAL's default, the same speaker a second time.
        ("openal", true),
        ("wasapi/{3ed2a6a1-fccb-48e0-98c6-82b9bf872b2a}", false),
        // macOS: every CoreAudio device again through AVFoundation.
        ("avfoundation/BuiltInSpeakerDevice", true),
        ("coreaudio/BuiltInSpeakerDevice", false),
        // Linux: the sound server's sinks are the native route; JACK's default is a server nobody runs.
        ("pulse/alsa_output.pci-0000_00_1f.3.analog-stereo", false),
        ("pipewire/bluez_output.F8_4E_17_5A_0B_21.1", false),
        ("jack", true),
        ("auto", false),
    ] {
        assert_eq!(is_second_route(id), left_out, "{id}");
    }
}

/// mpv's list on Linux Mint 22 (PipeWire with its PulseAudio server), shortened: each speaker through PipeWire,
/// PulseAudio and a dozen ALSA names.
const LINUX_MINT_22: [&str; 18] = [
    "auto",
    "pipewire",
    "pipewire/alsa_output.pci-0000_00_1b.0.analog-stereo",
    "pipewire/alsa_output.usb-Logitech_Inc._Logi_USB_Headset_H340-00.analog-stereo",
    "pulse/alsa_output.pci-0000_00_1b.0.analog-stereo",
    "pulse/alsa_output.usb-Logitech_Inc._Logi_USB_Headset_H340-00.analog-stereo",
    "alsa",
    "alsa/pipewire",
    "alsa/plughw:CARD=PCH,DEV=0",
    "alsa/sysdefault:CARD=PCH",
    "alsa/front:CARD=PCH,DEV=0",
    "alsa/surround51:CARD=PCH,DEV=0",
    "alsa/dmix:CARD=PCH,DEV=0",
    "alsa/hdmi:CARD=HDMI,DEV=0",
    "alsa/sysdefault:CARD=H340",
    "alsa/iec958:CARD=H340,DEV=0",
    "jack",
    "sdl",
];

fn mint_without(routes: &[&str]) -> Vec<&'static str> {
    LINUX_MINT_22.into_iter().filter(|id| !routes.iter().any(|route| id.starts_with(&format!("{route}/")))).collect()
}

/// DJ's test says PulseAudio; here PipeWire comes first, because mpv shows video unevenly through PulseAudio.
#[test]
fn linux_each_speaker_once_through_pipe_wire() {
    assert_eq!(
        offered(LINUX_MINT_22),
        [
            "auto",
            "pipewire/alsa_output.pci-0000_00_1b.0.analog-stereo",
            "pipewire/alsa_output.usb-Logitech_Inc._Logi_USB_Headset_H340-00.analog-stereo"
        ]
    );
}

#[test]
fn linux_without_pipe_wire_pulse_audio() {
    assert_eq!(
        offered(mint_without(&["pipewire"])),
        [
            "auto",
            "pulse/alsa_output.pci-0000_00_1b.0.analog-stereo",
            "pulse/alsa_output.usb-Logitech_Inc._Logi_USB_Headset_H340-00.analog-stereo"
        ]
    );
}

#[test]
fn linux_alsa_only_each_cards_default_and_hdmi() {
    assert_eq!(
        offered(mint_without(&["pipewire", "pulse"])),
        ["auto", "alsa/sysdefault:CARD=PCH", "alsa/hdmi:CARD=HDMI,DEV=0", "alsa/sysdefault:CARD=H340"]
    );
}

#[test]
fn windows_and_mac_unchanged() {
    assert_eq!(
        offered(["auto", "wasapi/{3ed2a6a1}", "openal", "coreaudio/BuiltInSpeakerDevice", "avfoundation/BuiltInSpeakerDevice"]),
        ["auto", "wasapi/{3ed2a6a1}", "coreaudio/BuiltInSpeakerDevice"]
    );
}

#[test]
fn sound_server_sinks() {
    for (id, sink) in [
        (
            "pulse/alsa_output.usb-Logitech_Inc._Logi_USB_Headset_H340-00.analog-stereo",
            Some("alsa_output.usb-Logitech_Inc._Logi_USB_Headset_H340-00.analog-stereo"),
        ),
        ("pipewire/bluez_output.F8_4E_17_5A_0B_21.1", Some("bluez_output.F8_4E_17_5A_0B_21.1")),
        ("alsa/sysdefault:CARD=H340", None),
        ("pulse", None),
        ("wasapi/{3ed2a6a1}", None),
        ("auto", None),
    ] {
        assert_eq!(sound_server_sink(id), sink, "{id}");
    }
}

/// Settings taken over from Ultrastar DJ name the PulseAudio route of a speaker that is now offered through PipeWire.
#[test]
fn saved_output_of_ultrastar_dj_is_found() {
    let device = |id: &str| OutputDevice { id: id.into(), name: id.into(), kind: OutputKind::Other };
    let offered = [device("auto"), device("pipewire/hall"), device("pipewire/booth")];
    let find = |saved| find_saved(saved, &offered).map(|d| d.id.as_str());

    assert_eq!(find("pulse/booth"), Some("pipewire/booth"));
    assert_eq!(find("pipewire/hall"), Some("pipewire/hall"));
    assert_eq!(find("auto"), Some("auto"));
    assert_eq!(find("pulse/gone"), None);
    assert_eq!(find("wasapi/{3ed2a6a1}"), None);
}
