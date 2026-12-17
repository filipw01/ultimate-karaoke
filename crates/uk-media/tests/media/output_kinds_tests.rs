use uk_core::timing::OutputKind::{Bluetooth, Display, Other};
use uk_media::outputs::classify;

#[test]
fn classify_outputs() {
    for (id, enumerator, form_factor, expected) in [
        // Windows: what the device registry says (JBL Charge 5, ARZOPA monitor, laptop speakers, a Bluetooth headset's
        // hands-free part).
        ("wasapi/{3ed2a6a1}", Some("BTHENUM"), Some(1), Bluetooth),
        ("wasapi/{2f0c29cf}", Some("BTHHFENUM"), Some(5), Bluetooth),
        ("wasapi/{045e1b6e}", Some("HDAUDIO"), Some(9), Display),
        ("wasapi/{db05aaee}", Some("HDAUDIO"), Some(1), Other),
        ("wasapi/{6eeaff21}", Some("USB"), Some(1), Other),
        // macOS: a Bluetooth device's uid is its address.
        ("coreaudio/F8-4E-17-5A-0B-21:output", None, None, Bluetooth),
        ("coreaudio/BuiltInSpeakerDevice", None, None, Other),
        // Linux: PulseAudio / PipeWire sink names.
        ("pulse/bluez_output.F8_4E_17_5A_0B_21.1", None, None, Bluetooth),
        ("pipewire/alsa_output.pci-0000_00_1f.3.hdmi-stereo", None, None, Display),
        ("pulse/alsa_output.pci-0000_00_1f.3.analog-stereo", None, None, Other),
        ("auto", None, None, Other),
    ] {
        assert_eq!(classify(id, enumerator, form_factor), expected, "{id}");
    }
}
