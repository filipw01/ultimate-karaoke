//! A microphone that another program has open: who, and the way to it through the sound server.

use uk_audio::InputAccess;
use uk_audio::port_audio::{
    STAY_ON_THE_DEVICE, Source, capture_channels, has_to_stay, is_sound_server, not_listed, owner_of, sources,
};

/// `LC_ALL=C pactl list sources` of the owner's computer, shortened: a wireless receiver, and what a speaker plays.
const SOURCES: &str = r#"Source #9148
	State: IDLE
	Name: alsa_input.usb-Nam_Tai_E_E_Products_Ltd._Wireless_Mic__013027464-00.analog-stereo
	Description: Sony Wireless SingStar Analogowe stereo
	Driver: PipeWire
	Sample Specification: s16le 2ch 48000Hz
	Monitor of Sink: n/a
	Properties:
		api.alsa.pcm.card = "4"
		alsa.card = "4"
		alsa.card_name = "Wireless Mic #013027464"
		alsa.device = "0"

Source #9149
	State: SUSPENDED
	Name: alsa_output.pci-0000_0e_00.6.analog-stereo.monitor
	Sample Specification: s32le 2ch 48000Hz
	Monitor of Sink: alsa_output.pci-0000_0e_00.6.analog-stereo
	Properties:
		alsa.card = "3"
		alsa.device = "0"

Source #9150
	Name: bluez_input.60:FD:A6:0F:BF:A2
	Sample Specification: s16le 1ch 16000Hz
	Monitor of Sink: n/a
	Properties:
		device.api = "bluez5"
"#;

#[test]
fn a_sound_cards_source_is_found_by_its_card() {
    let receiver = Source {
        name: "alsa_input.usb-Nam_Tai_E_E_Products_Ltd._Wireless_Mic__013027464-00.analog-stereo".into(),
        card: 4,
        device: 0,
        channels: 2,
    };
    assert_eq!(vec![receiver], sources(SOURCES), "not what a speaker plays, and nothing without a card");
    assert!(sources("Connection failure: Connection refused\n").is_empty());
}

#[test]
fn who_has_it_open() {
    let running = "state: RUNNING\nowner_pid   : 3197\ntrigger_time: 219904.444436286\n";
    assert_eq!(Some(3197), owner_of(&[running]));
    assert_eq!(None, owner_of(&["closed\n"]));
    assert_eq!(None, owner_of(&[running, "closed\n"]), "one more can open it");
    assert_eq!(Some(0), owner_of(&["state: RUNNING\n"]), "nobody says who");
    assert_eq!(None, owner_of(&[]));
    assert!(is_sound_server("pipewire") && is_sound_server("pulseaudio") && !is_sound_server("ultrastardx"));
}

#[test]
fn what_portaudio_leaves_out_is_known() {
    let live =
        ["Receiver: USB Audio (hw:0,0)", "Receiver: USB Audio (hw:4,0)", "Board: Analog (hw:3,0)"].map(str::to_owned).into();
    let listed = [("Receiver: USB Audio (hw:0,0)", true), ("Board: Analog (hw:3,0)", false), ("pipewire", true)];
    assert_eq!(vec!["Board: Analog (hw:3,0)", "Receiver: USB Audio (hw:4,0)"], not_listed(&listed, &live));
}

#[test]
fn as_many_channels_as_the_driver_offers() {
    let stream = "X : USB Audio\n\nPlayback:\n  Interface 2\n    Channels: 6\n\nCapture:\n  Status: Stop\n  Interface 1\n    Channels: 1\n  Interface 1\n    Channels: 2\n";
    assert_eq!(Some(2), capture_channels(stream));
    assert_eq!(None, capture_channels("X : USB Audio\n\nPlayback:\n    Channels: 6\n"));
}

/// Without that PipeWire gives us another microphone when ours is not there: the wrong singer is scored.
#[test]
fn only_where_a_stream_stays_on_its_microphone() {
    assert!(has_to_stay(Some("{ node.dont-fallback = true node.linger = true }")));
    assert!(!has_to_stay(Some("{ node.dont-fallback = true }")), "PipeWire would end it");
    assert!(!has_to_stay(None));
    assert!(!has_to_stay(Some("{ node.latency = 512/48000 }")));
    assert!(!has_to_stay(Some("{ node.dont-fallback = false node.linger = true }")));
    assert!(has_to_stay(Some(STAY_ON_THE_DEVICE)), "what the app sets");
    assert!(STAY_ON_THE_DEVICE.contains("node.dont-reconnect = true"), "not moved to another default");
}

#[test]
fn the_reason_is_told() {
    let in_use = |by: Option<&str>| InputAccess::InUse { by: by.map(Into::into) }.note();
    assert_eq!(None, InputAccess::Direct.note());
    assert_eq!(Some("In use by Zoom".into()), in_use(Some("Zoom")));
    assert_eq!(Some("In use by another program".into()), in_use(None));
    assert_eq!(Some("Cannot be opened".into()), InputAccess::Refused.note());
    let shared = InputAccess::Shared { with: "PipeWire".into() };
    assert_eq!(Some("Shared with other programs through PipeWire".into()), shared.note());
    assert!(shared.later_ms() > 0.0 && InputAccess::Direct.later_ms() == 0.0);
}
