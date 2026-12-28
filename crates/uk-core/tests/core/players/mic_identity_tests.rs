//! A slot is a microphone with a name, a colour and a mark (D22).

use uk_core::players::{MicColor, MicMark, PlayerConfig};

#[test]
fn a_new_microphone_has_the_colour_of_its_number_no_name_and_no_mark() {
    let colors: Vec<MicColor> = (1..=8).map(|id| PlayerConfig::new(id).mic_color()).collect();

    use MicColor::{Blue, Green, Orange, Purple, Red, Teal, White, Yellow};
    assert_eq!(vec![Blue, Red, Green, Yellow, Purple, Orange, Teal, White], colors);
    assert_eq!(None, PlayerConfig::new(1).mic_name);
    assert_eq!(MicMark::Plain, PlayerConfig::new(1).mark);
}

#[test]
fn ten_colours_and_four_marks_by_their_keys() {
    let keys: Vec<&str> = MicColor::ALL.iter().map(|color| color.key()).collect();

    assert_eq!(vec!["blue", "red", "yellow", "green", "violet", "orange", "white", "pink", "purple", "teal"], keys);
    assert!(MicColor::ALL.iter().all(|color| MicColor::from_key(color.key()) == Some(*color)));
    assert_eq!(None, MicColor::from_key("mint"));
    let marks: Vec<String> = MicMark::ALL.iter().map(|mark| serde_json::to_string(mark).unwrap()).collect();
    assert_eq!(vec![r#""plain""#, r#""striped""#, r#""dotted""#, r#""ring""#], marks);
}

#[test]
fn a_chosen_colour_is_kept_as_its_key() {
    let mic = PlayerConfig::new(1).with_color(MicColor::Violet);

    assert_eq!("violet", mic.color);
    assert_eq!(MicColor::Violet, mic.mic_color());
}

#[test]
fn an_unknown_colour_key_falls_back_to_the_colour_of_the_number() {
    let mic = PlayerConfig { color: "mint".into(), ..PlayerConfig::new(2) };

    assert_eq!(MicColor::Red, mic.mic_color());
}

#[test]
fn an_unnamed_microphone_is_called_by_its_number() {
    assert_eq!("Microphone 3", PlayerConfig::new(3).mic_label());

    let named = PlayerConfig { mic_name: Some("Red, taped".into()), ..PlayerConfig::new(3) };
    assert_eq!("Red, taped", named.mic_label());
}

#[test]
fn the_screen_shows_who_holds_it_else_the_microphone() {
    let mic = PlayerConfig { mic_name: Some("Red, taped".into()), ..PlayerConfig::new(2) };
    assert_eq!("Red, taped", mic.screen_name());

    let held = PlayerConfig { singer_name: Some("Anna".into()), ..mic };
    assert_eq!("Anna", held.screen_name());
    assert_eq!("Microphone 1", PlayerConfig::new(1).screen_name());
}

#[test]
fn a_slot_saved_before_has_no_name_no_mark_and_its_colour() {
    let old: PlayerConfig = serde_json::from_str(r#"{"id":2,"active":true,"singerName":"Ola","color":"red"}"#).unwrap();

    assert_eq!(None, old.mic_name);
    assert_eq!(MicMark::Plain, old.mark);
    assert_eq!(MicColor::Red, old.mic_color());
    assert_eq!(Some("Ola".into()), old.singer_name);
}

#[test]
fn name_and_mark_are_saved_and_read_back() {
    let mic =
        PlayerConfig { mic_name: Some("Kitchen".into()), mark: MicMark::Ring, ..PlayerConfig::new(4) }.with_color(MicColor::Pink);
    let json = serde_json::to_string(&mic).unwrap();

    assert!(json.contains(r#""micName":"Kitchen""#) && json.contains(r#""mark":"ring""#), "{json}");
    assert!(json.contains(r#""color":"pink""#), "{json}");
    assert_eq!(mic, serde_json::from_str::<PlayerConfig>(&json).unwrap());
}

#[test]
fn no_microphone_name_and_no_mark_write_nothing() {
    let json = serde_json::to_string(&PlayerConfig::new(1)).unwrap();

    assert!(!json.contains("micName") && !json.contains("mark"), "{json}");
}
