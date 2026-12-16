use uk_core::displays::single_screen::{SingleScreenMode, is_active, players_on};
use uk_core::displays::{DisplayConfig, DisplayId};

#[test]
fn is_active_follows_mode_and_screens() {
    for (mode, screens, expected) in [
        (SingleScreenMode::Automatic, 1, true),
        (SingleScreenMode::Automatic, 2, false),
        (SingleScreenMode::On, 3, true),
        (SingleScreenMode::Off, 1, false),
    ] {
        assert_eq!(expected, is_active(mode, screens), "{mode:?}, {screens} screens");
    }
}

#[test]
fn players_on_single_screen_display_one_shows_everyone_display_two_none() {
    let first = DisplayConfig::new(DisplayId::Beamer1, vec![2, 1]);
    let second = DisplayConfig::new(DisplayId::Beamer2, vec![4, 3]);

    assert_eq!(vec![1, 2, 3, 4], players_on(DisplayId::Beamer1, &first, &second, true));
    assert!(players_on(DisplayId::Beamer2, &first, &second, true).is_empty());
}

#[test]
fn players_on_two_screens_as_assigned() {
    let first = DisplayConfig::new(DisplayId::Beamer1, vec![1, 2]);
    let second = DisplayConfig::new(DisplayId::Beamer2, vec![3]);

    assert_eq!(vec![1, 2], players_on(DisplayId::Beamer1, &first, &second, false));
    assert_eq!(vec![3], players_on(DisplayId::Beamer2, &first, &second, false));
}
