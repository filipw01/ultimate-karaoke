use uk_core::players::PlayerConfig;

fn player(mix_muted: bool) -> PlayerConfig {
    PlayerConfig { mix_muted, ..PlayerConfig::new(1) }
}

#[test]
fn muted_in_the_game_player_is_silent_during_a_song() {
    assert!(player(true).muted_in_monitor(true));
}

#[test]
fn muted_in_the_game_player_is_still_heard_in_the_mic_test() {
    // Regression: the Game Player's mute also silenced the Audio Input test — the host could not hear the mic being set up.
    assert!(!player(true).muted_in_monitor(false));
}

#[test]
fn not_muted_is_always_heard() {
    for during_song in [true, false] {
        assert!(!player(false).muted_in_monitor(during_song));
    }
}
