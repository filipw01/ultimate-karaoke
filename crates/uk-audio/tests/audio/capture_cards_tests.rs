//! Port of `AlsaCaptureCardsTests.cs` and of what `MicPresenceTests.cs` says about card numbers.

use std::collections::HashSet;

use uk_audio::port_audio::{capture_names, hw_name, locate};

/// `/proc/asound` of the owner's computer: two wireless receivers, HDMI outputs, sound on the board.
const CARDS: &str = " 0 [Mic000654321   ]: USB-Audio - Wireless Mic #000654321
                      Nam Tai E&E Products Ltd. Wireless Mic #000654321 at usb-0000:0e:00.3-2, full s
 1 [HDMI           ]: HDA-Intel - HDA ATI HDMI
                      HDA ATI HDMI at 0xdfca0000 irq 105
 3 [Generic_1      ]: HDA-Intel - HD-Audio Generic
                      HD-Audio Generic at 0xdf780000 irq 106
 4 [Mic000123456   ]: USB-Audio - Wireless Mic #000123456
                      Nam Tai E&E Products Ltd. Wireless Mic #000123456 at usb-0000:0c:00.0-8, full s
";
const PCM: &str = "00-00: USB Audio : USB Audio : capture 1
01-03: HDMI 0 : HDMI 0 : playback 1
03-00: ALC897 Analog : ALC897 Analog : playback 1 : capture 1
03-02: ALC897 Alt Analog : ALC897 Alt Analog : capture 1
04-00: USB Audio : USB Audio : capture 1
";

const A4: &str = "Wireless Mic #000123456: USB Audio (hw:4,0)";
const A5: &str = "Wireless Mic #000123456: USB Audio (hw:5,0)";
const B0: &str = "Wireless Mic #000654321: USB Audio (hw:0,0)";

fn set(names: &[&str]) -> HashSet<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[test]
fn names_capture_devices_as_portaudio_does() {
    let expected = set(&["HD-Audio Generic: ALC897 Alt Analog (hw:3,2)", "HD-Audio Generic: ALC897 Analog (hw:3,0)", A4, B0]);
    assert_eq!(expected, capture_names(CARDS, PCM));
}

#[test]
fn an_unplugged_receiver_is_gone() {
    let pcm: String = PCM.lines().filter(|l| !l.starts_with("04-")).map(|l| format!("{l}\n")).collect();
    assert!(!capture_names(CARDS, &pcm).contains(A4));
}

#[test]
fn hw_names() {
    let rows = [
        (A4, Some("hw:4,0")),
        ("HD-Audio Generic: ALC897 Alt Analog (hw:3,2)", Some("hw:3,2")),
        ("pipewire", None),
        ("MacBook Pro Microphone", None),
        ("Mic (hw:x)", None),
    ];
    for (name, expected) in rows {
        assert_eq!(expected, hw_name(name), "{name}");
    }
}

#[test]
fn a_receiver_is_found_under_another_card_number() {
    let known = [("a", A4), ("b", B0)];
    let found = locate(&known, &set(&[B0, A5]));
    assert_eq!((Some(A5), Some(B0)), (found.get("a").map(String::as_str), found.get("b").map(String::as_str)));
    assert_eq!(Some(A4), locate(&known, &set(&[A4, A5])).get("a").map(String::as_str));
    assert!(!locate(&known, &set(&[B0])).contains_key("a"));
}

#[test]
fn two_of_the_same_name_are_not_guessed() {
    let twin = |n: u32| format!("USB Audio Device: USB Audio (hw:{n},0)");
    let (one, two, three, four) = (twin(1), twin(2), twin(3), twin(4));
    let known = [("x", one.as_str()), ("x (2)", two.as_str())];
    assert!(locate(&known, &set(&[&three, &four])).is_empty(), "which is which?");
    assert!(locate(&known, &set(&[&three])).is_empty());
    let found = locate(&known, &set(&[&two]));
    assert_eq!(vec![&"x (2)"], found.keys().collect::<Vec<_>>(), "the one that stays is not taken for the one that left");
    assert_eq!(2, locate(&known, &set(&[&two, &three])).len(), "only one is missing, so it is that one");
}

#[test]
#[cfg(target_os = "linux")]
fn a_twin_keeps_its_id_when_the_other_one_is_gone() {
    use uk_audio::port_audio::number_twins;
    let names = |numbers: &[u32]| numbers.iter().map(|n| format!("Mic: USB Audio (hw:{n},0)")).collect::<Vec<_>>();
    assert_eq!(["Mic: USB Audio", "Mic: USB Audio (2)"], number_twins(&names(&[1, 2]), &[])[..]);
    let known = [("Mic: USB Audio", "Mic: USB Audio (hw:1,0)"), ("Mic: USB Audio (2)", "Mic: USB Audio (hw:2,0)")];
    assert_eq!(["Mic: USB Audio (2)"], number_twins(&names(&[2]), &known)[..]);
    assert_eq!(["Mic: USB Audio (2)", "Mic: USB Audio"], number_twins(&names(&[2, 5]), &known)[..]);
}
