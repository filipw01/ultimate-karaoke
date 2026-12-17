//! Port of `SoundServerSinkTests.cs`, and what happens to ALSA's card numbers.

use uk_audio::port_audio::{is_sink_pcm, sink_pcm, stable_id};

const HEADSET: &str = "alsa_output.usb-Logitech_Inc._Logi_USB_Headset_H340-00.analog-stereo";

#[test]
fn pipewire_plugin_first() {
    let names = ["HDA Intel PCH: ALC282 Analog (hw:0,0)", "sysdefault", "pulse", "pipewire", "default"];
    assert_eq!(Some(format!("pipewire:NODE={HEADSET}")), sink_pcm(HEADSET, names));
}

#[test]
fn pulseaudio_plugin_otherwise() {
    assert_eq!(Some(format!("pulse:DEVICE={HEADSET}")), sink_pcm(HEADSET, ["sysdefault", "pulse", "default"]));
}

#[test]
fn no_plugin_none() {
    assert_eq!(None, sink_pcm(HEADSET, ["HDA Intel PCH: ALC282 Analog (hw:0,0)", "default"]));
}

/// ALSA reads "," as the next argument and quotes as string delimiters: such a name would open something else.
#[test]
fn names_alsa_cannot_carry_none() {
    for sink in ["odd,sink", "odd\"sink", "odd sink", ""] {
        assert_eq!(None, sink_pcm(sink, ["pipewire"]), "{sink:?}");
    }
}

#[test]
fn recognises_sink_pcms() {
    let rows = [
        (format!("pipewire:NODE={HEADSET}"), true),
        (format!("pulse:DEVICE={HEADSET}"), true),
        ("pipewire".to_owned(), false),
        ("Logi USB Headset H340: Audio (hw:2,0)".to_owned(), false),
    ];
    for (id, expected) in rows {
        assert_eq!(expected, is_sink_pcm(&id), "{id}");
    }
}

#[test]
fn a_card_number_is_not_part_of_an_id() {
    let rows = [
        ("Wireless Mic #121053668: USB Audio (hw:4,0)", "Wireless Mic #121053668: USB Audio"),
        ("USB Audio (hw:1,0) (2)", "USB Audio (2)"),
        ("Built-in Microphone", "Built-in Microphone"),
        ("pipewire", "pipewire"),
        ("Mic (hw:x)", "Mic (hw:x)"),
    ];
    for (name, id) in rows {
        assert_eq!(id, stable_id(name));
    }
}
