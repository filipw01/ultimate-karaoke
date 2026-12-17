use uk_core::game::Difficulty;
use uk_core::players::PlayerConfig;

/// In C# on the app-wide one, which is gone here (D13): `uk-store` gives a saved one to the players.
#[test]
fn player_without_own_difficulty_sings_on_the_default() {
    let player: PlayerConfig = serde_json::from_str(r#"{"id":1,"color":"blue"}"#).unwrap();

    assert_eq!(None, player.difficulty);
    assert_eq!(Difficulty::Easy, player.difficulty());
}

#[test]
fn own_difficulty_wins_over_the_default() {
    let player = PlayerConfig { difficulty: Some(Difficulty::Hard), ..PlayerConfig::new(2) };

    assert_eq!(Difficulty::Hard, player.difficulty());
}

/// Older versions of Ultrastar DJ ignore the unknown property; the value is one of the names they already know.
#[test]
fn own_difficulty_is_saved_as_a_new_property_with_an_existing_name() {
    let json = serde_json::to_string(&PlayerConfig { difficulty: Some(Difficulty::Hard), ..PlayerConfig::new(1) }).unwrap();

    assert!(json.contains(r#""difficulty":"Hard""#), "{json}");
    assert_eq!(Some(Difficulty::Hard), serde_json::from_str::<PlayerConfig>(&json).unwrap().difficulty);
}

#[test]
fn no_own_difficulty_writes_nothing() {
    assert!(!serde_json::to_string(&PlayerConfig::new(1)).unwrap().contains("difficulty"));
}
