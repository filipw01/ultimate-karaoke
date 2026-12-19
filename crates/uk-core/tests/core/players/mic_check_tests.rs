//! Not from C#: what was heard before a song, and Pass and Take (D22, rule 8 of `docs/ui`).

use super::mic_plan_tests::{mic, name, solo};
use uk_core::players::{Heard, MicCheck, MicNow, Swap, Who, pass, plan_mics, take};

/// Anna on 1, Bob on 2; 3 lies free.
fn check() -> MicCheck {
    MicCheck::new(plan_mics(&solo(&["Anna", "Bob"]), &[mic(1, "Anna", 0), mic(2, "Bob", 0), mic(3, "", 0)]))
}

#[test]
fn a_voice_in_a_planned_microphone_makes_its_singer_ready() {
    let mut check = check();

    assert_eq!(Heard::Ready(name("Bob")), check.voice_in(2));
    assert!(!check.may_start());
    assert_eq!(Heard::Nothing, check.voice_in(2), "heard before");
    assert_eq!(Heard::Ready(name("Anna")), check.voice_in(1));
    assert!(check.may_start());
}

#[test]
fn the_one_voice_nobody_expected_while_one_singer_is_silent_swaps_the_two() {
    let mut check = check();
    check.voice_in(1);

    let heard = check.voice_in(3);

    assert_eq!(Heard::Swapped(Swap { who: name("Bob"), planned: 2, now: 3 }), heard);
    assert_eq!(Some(3), check.plan.mic_of(&name("Bob")));
    assert!(check.may_start());
}

#[test]
fn an_unexpected_voice_while_two_are_silent_is_nobody_clearly() {
    let mut check = check();

    assert_eq!(Heard::Nothing, check.voice_in(3));
    assert_eq!(Some(2), check.plan.mic_of(&name("Bob")));
    assert!(!check.may_start());
}

#[test]
fn two_unexpected_voices_swap_nothing() {
    let mics = [mic(1, "Anna", 0), mic(2, "Bob", 0), mic(3, "", 0), mic(4, "", 0)];
    let mut check = MicCheck::new(plan_mics(&solo(&["Anna", "Bob"]), &mics));
    check.voice_in(3);
    check.voice_in(1);

    assert_eq!(Heard::Nothing, check.voice_in(4));
    assert_eq!(Some(2), check.plan.mic_of(&name("Bob")));
}

#[test]
fn the_planned_microphone_heard_after_a_swap_is_unexpected_in_its_turn() {
    let mut check = check();
    check.voice_in(1);
    check.voice_in(3);

    assert_eq!(Heard::Nothing, check.voice_in(2));
    assert_eq!(Some(3), check.plan.mic_of(&name("Bob")));
}

#[test]
fn a_swapped_take_says_nobody_hands_it_over() {
    let mics = [mic(1, "Anna", 0), mic(2, "Dora", 0), mic(3, "Eve", 5)];
    let mut check = MicCheck::new(plan_mics(&solo(&["Anna", "Bob"]), &mics));
    assert_eq!(Some(name("Dora")), check.plan.takes[1].from, "Dora sang longer ago than Eve");
    check.voice_in(1);

    check.voice_in(3);

    let bob = &check.plan.takes[1];
    assert_eq!((Some(3), None, false, true), (bob.mic, bob.from.clone(), bob.keeps, bob.heard));
}

#[test]
fn a_swap_waits_for_its_singer_to_say_yes() {
    let mut check = check();
    check.voice_in(1);
    check.voice_in(3);

    assert_eq!(vec![Swap { who: name("Bob"), planned: 2, now: 3 }], check.swaps().collect::<Vec<_>>());
    assert!(check.confirm(&name("bob")));
    assert_eq!(0, check.swaps().count());
    assert!(!check.confirm(&name("Bob")));
    assert_eq!(Some(3), check.plan.mic_of(&name("Bob")));
}

#[test]
fn not_theirs_takes_the_swap_back_and_that_voice_swaps_nothing_any_more() {
    let mut check = check();
    check.voice_in(1);
    check.voice_in(3);

    assert!(check.not_theirs(&name("Bob")));

    let bob = &check.plan.takes[1];
    assert_eq!((Some(2), true, false), (bob.mic, bob.keeps, bob.heard), "as planned, still to be heard");
    assert!(!check.may_start());
    assert_eq!(Heard::Nothing, check.voice_in(3));
    assert_eq!(Heard::Ready(name("Bob")), check.voice_in(2));
    assert!(!check.not_theirs(&name("Bob")));
}

#[test]
fn a_singer_without_a_microphone_does_not_hold_the_song_up() {
    let mut check = MicCheck::new(plan_mics(&solo(&["Anna", "Bob"]), &[mic(1, "", 0)]));

    check.voice_in(1);

    assert!(check.may_start());
}

fn holders(mics: &[MicNow]) -> Vec<(Option<Who>, u64)> {
    mics.iter().map(|now| (now.holder.clone(), now.idle_since)).collect()
}

#[test]
fn take_puts_down_the_one_held_before() {
    let mics = [mic(1, "Anna", 0), mic(2, "Bob", 0), mic(3, "", 2)];

    let after = take(&mics, 2, name("anna"), 9);

    assert_eq!(vec![(None, 9), (Some(name("anna")), 0), (None, 2)], holders(&after));
}

#[test]
fn pass_hands_it_to_somebody_else() {
    let mics = [mic(1, "Anna", 0), mic(2, "Carl", 3)];

    let after = pass(&mics, 1, name("Bob"), 9);

    assert_eq!(vec![(Some(name("Bob")), 0), (Some(name("Carl")), 3)], holders(&after));
}

#[test]
fn pass_to_somebody_who_holds_another_leaves_that_one_on_the_table() {
    let mics = [mic(1, "Anna", 0), mic(2, "Bob", 3)];

    let after = pass(&mics, 1, name("Bob"), 9);

    assert_eq!(vec![(Some(name("Bob")), 0), (None, 9)], holders(&after));
}
