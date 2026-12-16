use std::collections::HashSet;

use crate::set;
use uk_core::playback::output_presence::{SYSTEM_DEFAULT, is_missing, replacement};

fn present() -> HashSet<String> {
    set(&["coreaudio/speakers", "coreaudio/lg-tv"])
}

#[test]
fn is_missing_only_for_a_real_device_that_is_gone() {
    assert!(is_missing("coreaudio/beamer", &present()));
    assert!(!is_missing("coreaudio/lg-tv", &present()));
    assert!(!is_missing(SYSTEM_DEFAULT, &present()));
}

#[test]
fn system_default_is_never_missing() {
    assert!(!is_missing(SYSTEM_DEFAULT, &set(&[])));
}

#[test]
fn replacement_is_the_speaker_the_system_plays_on_now() {
    // The Bluetooth speaker left; the OS switched to the laptop speakers. Pinned to those, so the speaker
    // coming back (and the OS making it its default again) does not take the game with it.
    assert_eq!("coreaudio/speakers", replacement("coreaudio/jbl", &present(), [Some("coreaudio/speakers")]));
}

#[test]
fn replacement_skips_candidates_that_are_gone_or_the_lost_one() {
    // The OS still names the lost device (not switched yet), the next source names one that is unplugged.
    let defaults = [Some("coreaudio/jbl"), Some("coreaudio/beamer"), None, Some("coreaudio/lg-tv")];
    assert_eq!("coreaudio/lg-tv", replacement("coreaudio/jbl", &present(), defaults));
}

#[test]
fn replacement_none_known_system_default() {
    assert_eq!(SYSTEM_DEFAULT, replacement("coreaudio/jbl", &present(), [None, None]));
}
