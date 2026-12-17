//! Port of `SoundServerSinkTests.cs`, and what happens to ALSA's card numbers.

use uk_audio::LineStats;
use uk_audio::port_audio::{OUTPUT_BLOCK_FRAMES, is_sink_pcm, sink_output_latency_sec, sink_pcm, stable_id};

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

/// DJ asks for four blocks. Two are enough with short PipeWire cycles (`an_output_with_the_shortest_buffer_runs_at_full_speed`), and the
/// singers hear themselves sooner.
#[test]
fn a_sink_is_never_given_less_than_two_blocks() {
    for (low_sec, rate) in [(0.0, 48000.0), (0.0087, 44100.0), (0.0087, 48000.0), (0.0116, 44100.0)] {
        assert_eq!(2.0 * OUTPUT_BLOCK_FRAMES as f64 / rate, sink_output_latency_sec(low_sec, rate));
    }
    assert_eq!(0.1, sink_output_latency_sec(0.1, 44100.0), "more stays as it is");
}

#[test]
fn an_output_that_ran_slow_is_told_from_one_that_did_not() {
    let speed = |frames, ran_sec| LineStats { frames, ran_sec, ..LineStats::default() }.speed(44100.0);
    assert!(speed(37_888, 3.0).unwrap() < 0.9, "DJ's broken stream: 29 %");
    assert!(speed(132_000, 3.0).unwrap() > 0.9, "full speed, one block short");
    assert_eq!(None, speed(10_000, 1.5), "too short to judge");
}
