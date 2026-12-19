use crate::set;
use uk_core::players::mic_presence::{describe, diff, missing, on_devices};
use uk_core::players::{MicBinding, MicChannelSide, PlayerConfig};

fn player(id: i32, mic: Option<(&str, MicChannelSide)>) -> PlayerConfig {
    PlayerConfig { mic: mic.map(|(device, side)| MicBinding::new(device, side)), ..PlayerConfig::new(id) }
}

fn players() -> [PlayerConfig; 4] {
    [
        player(1, Some(("SingStar", MicChannelSide::Left))),
        player(2, Some(("SingStar", MicChannelSide::Right))),
        player(3, Some(("USB Mic", MicChannelSide::Left))),
        player(4, None),
    ]
}

fn ids(players: &[&PlayerConfig]) -> Vec<i32> {
    players.iter().map(|p| p.id).collect()
}

#[test]
fn missing_device_gone_lists_every_player_on_it() {
    assert_eq!(vec![1, 2], ids(&missing(&players(), &set(&["USB Mic"]))));
}

#[test]
fn missing_player_without_mic_is_never_missing() {
    assert!(missing(&players(), &set(&["SingStar", "USB Mic"])).is_empty());
}

#[test]
fn diff_reports_added_and_removed() {
    let c = diff(&set(&["SingStar", "Built-in"]), &set(&["Built-in", "USB Mic"]));

    assert_eq!(vec!["USB Mic"], c.added);
    assert_eq!(vec!["SingStar"], c.removed);
    assert!(!c.is_empty());
}

#[test]
fn diff_same_sets_is_empty() {
    assert!(diff(&set(&["A"]), &set(&["A"])).is_empty());
}

#[test]
fn on_finds_players_bound_to_devices() {
    assert_eq!(vec![3], ids(&on_devices(&players(), &["USB Mic"])));
    assert_eq!(vec![1, 2], ids(&on_devices(&players(), &["SingStar"])));
}

#[test]
fn describe_names_the_microphone_and_device() {
    assert_eq!("Microphone 2 (SingStar, Right)", describe(&players()[1]));
}

mod mic_binding_tests {
    use super::*;

    #[test]
    fn conflicts_with_same_device() {
        use MicChannelSide::{Left, Mono, Right};
        for (a, b, expected) in [
            (Left, Left, true),
            (Left, Right, false), // L and R of one dongle: two singers
            (Mono, Left, true),   // mono uses both sides
            (Right, Mono, true),
            (Mono, Mono, true),
        ] {
            assert_eq!(expected, MicBinding::new("SingStar", a).conflicts_with(&MicBinding::new("SingStar", b)), "{a:?} / {b:?}");
        }
    }

    #[test]
    fn conflicts_with_other_device_never() {
        let mono = |device: &str| MicBinding::new(device, MicChannelSide::Mono);
        assert!(!mono("SingStar").conflicts_with(&mono("SingStar (2)")));
    }
}
