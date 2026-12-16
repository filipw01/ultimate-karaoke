use uk_core::displays::{DisplayConfig, DisplayId};

#[test]
fn default_has_no_players() {
    // C# has a factory for an empty display; here it is an empty list.
    let config = DisplayConfig::new(DisplayId::Beamer2, Vec::new());

    assert_eq!(DisplayId::Beamer2, config.id);
    assert!(config.player_ids.is_empty());
}
