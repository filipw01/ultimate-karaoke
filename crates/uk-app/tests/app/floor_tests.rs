use uk_app::floor::{Floor, FloorWho, Lane};
use uk_audio::mics::{OwnPitch, VoiceEvent};
use uk_core::players::{Heard, NextSinger, Swap, Who};

fn held(mic: i32) -> VoiceEvent {
    VoiceEvent::Heard { player_id: mic, level_db: -20.0, lead_db: Some(20.0), rise_db: None, own_pitch: OwnPitch::No }
}

/// Heard, but the room or the TV: not clearly louder than the others.
fn on_the_table(mic: i32) -> VoiceEvent {
    VoiceEvent::Heard { player_id: mic, level_db: -40.0, lead_db: Some(2.0), rise_db: None, own_pitch: OwnPitch::No }
}

fn name(name: &str) -> Who {
    Who::Name(name.into())
}

fn sings(who: Who) -> NextSinger {
    NextSinger { who, voice: None }
}

fn floor(usable: &[i32]) -> Floor {
    let mut floor = Floor::new();
    floor.set_usable(usable);
    floor
}

/// (who, mic, heard) of every lane.
fn lanes(floor: &Floor) -> Vec<(FloorWho, Option<i32>, bool)> {
    floor.view().lanes.into_iter().map(|take| (take.who, take.mic, take.heard)).collect()
}

fn voice(mic: i32) -> FloorWho {
    FloorWho::Voice(mic)
}

fn named(name: &str) -> FloorWho {
    FloorWho::Name(name.into())
}

/// Ola sings on 1 and Ania on 2, and the song ends.
fn after_ola_and_ania(usable: &[i32]) -> Floor {
    let mut floor = floor(usable);
    floor.prepare(1, vec![sings(name("Ola")), sings(name("Ania"))], 1);
    floor.start();
    floor.ended();
    floor
}

#[test]
fn nobody_known_every_usable_microphone_sings() {
    let mut floor = floor(&[1, 2, 4]);
    floor.prepare(1, vec![], 1);
    assert_eq!(lanes(&floor), [(voice(1), Some(1), false), (voice(2), Some(2), false), (voice(4), Some(4), false)]);
    assert!(!floor.may_start());

    assert_eq!(floor.hear(&on_the_table(2)), None, "the TV in a microphone on the table is nobody");
    assert_eq!(floor.hear(&held(2)), Some(Heard::Ready(Who::Voice(2))));
    assert_eq!(lanes(&floor).len(), 3, "the lanes stay");
    floor.hear(&held(1));
    assert!(!floor.may_start(), "4 was not heard yet: only Start or Enter starts it");
    floor.hear(&held(4));
    assert!(floor.may_start());

    let started = floor.start();
    assert_eq!(started[0], Lane { mic: 1, name: None, voice: None });
    assert_eq!(floor.hear(&held(3)), None, "nothing is planned during a song");
}

#[test]
fn unnamed_songs_are_for_who_sang_before_and_who_picked_up_a_microphone() {
    let mut floor = after_ola_and_ania(&[1, 2, 3]);
    assert_eq!(floor.view().mics[0].holder, Some(named("Ola")), "they hold their microphones");

    floor.prepare(2, vec![], 1);
    assert_eq!(lanes(&floor), [(named("Ola"), Some(1), false), (named("Ania"), Some(2), false)]);
    // Somebody picks up the third one: a lane fills
    assert_eq!(floor.hear(&held(3)), Some(Heard::Ready(Who::Voice(3))));
    assert_eq!(lanes(&floor)[2], (voice(3), Some(3), true));
    floor.hear(&held(1));
    floor.hear(&held(1));
    assert!(!floor.may_start(), "a repeated voice is a confirmation, not a new microphone");
    floor.hear(&held(2));
    assert!(floor.may_start());
    let names: Vec<_> = floor.start().into_iter().map(|lane| (lane.mic, lane.name)).collect();
    assert_eq!(names, [(1, Some("Ola".into())), (2, Some("Ania".into())), (3, None)]);
}

#[test]
fn a_microphone_held_before_the_song_is_queued_counts_too() {
    let mut floor = after_ola_and_ania(&[1, 2, 3, 4]);
    floor.hear(&held(4));
    floor.prepare(2, vec![], 2);
    let singers: Vec<_> = floor.view().lanes.into_iter().map(|take| (take.who, take.voice, take.heard)).collect();
    assert_eq!(
        singers,
        [(named("Ola"), Some(0), false), (named("Ania"), Some(1), false), (voice(4), Some(0), false)],
        "in a duet the voices alternate; ready only with a voice heard after the plan"
    );
}

#[test]
fn named_singers_get_their_plan_and_a_swap() {
    let mut floor = after_ola_and_ania(&[1, 2, 3]);
    floor.prepare(2, vec![sings(name("Ben")), NextSinger { who: name("Ola"), voice: Some(1) }], 2);
    let plan = floor.view().lanes;
    assert_eq!((plan[0].mic, &plan[0].from, plan[0].voice), (Some(3), &None, Some(0)), "Ben takes the free one");
    assert_eq!((plan[1].mic, plan[1].keeps, plan[1].voice), (Some(1), true, Some(1)), "Ola keeps hers, a phone set her voice");

    floor.hear(&held(1));
    // Ben took Ania's microphone instead of the free one
    assert_eq!(floor.hear(&held(2)), Some(Heard::Swapped(Swap { who: name("Ben"), planned: 3, now: 2 })));
    assert!(floor.may_start());
    floor.start();
    floor.ended();
    assert_eq!(floor.view().mics[1].holder, Some(named("Ben")));
}

#[test]
fn a_microphone_switched_off_is_planned_again() {
    let mut floor = after_ola_and_ania(&[1, 2, 3]);
    floor.prepare(2, vec![], 1);
    floor.hear(&held(1));
    floor.set_usable(&[1, 3]);
    assert_eq!(lanes(&floor), [(named("Ola"), Some(1), true), (named("Ania"), Some(3), false)], "heard stays heard");
    assert_eq!(floor.hear(&held(2)), None, "a microphone that is not usable says nothing");
}

#[test]
fn a_phone_hands_a_microphone_over() {
    let mut floor = after_ola_and_ania(&[1, 2]);
    floor.take(1, name("Ben"));
    assert_eq!(floor.mics()[0].holder, Some(name("Ben")));
    let mics = floor.view().mics;
    assert_eq!((mics[0].holder.clone(), mics[1].holder.clone()), (Some(named("Ben")), Some(named("Ania"))));
    floor.prepare(2, vec![sings(name("Ben"))], 1);
    assert!(floor.view().lanes[0].keeps);
}

#[test]
fn speaking_follows_the_voice() {
    let mut floor = floor(&[1, 2]);
    floor.hear(&on_the_table(2));
    assert!(floor.view().mics[1].speaking);
    floor.hear(&VoiceEvent::Quiet { player_id: 2 });
    assert!(!floor.view().mics[1].speaking);
    assert!(floor.view().lanes.is_empty(), "no song is coming");
}

#[test]
fn during_a_song_the_lanes_stay() {
    let mut floor = after_ola_and_ania(&[1, 2, 3]);
    floor.prepare(2, vec![], 1);
    floor.start();
    floor.set_usable(&[1, 3]);
    floor.take(1, name("Ben"));
    assert_eq!(floor.mics()[0].holder, Some(name("Ben")));
    assert_eq!(lanes(&floor), [(named("Ola"), Some(1), false), (named("Ania"), Some(2), false)]);
    floor.ended();
    let holders: Vec<_> = floor.view().mics.into_iter().map(|mic| mic.holder).collect();
    assert_eq!(holders[..2], [Some(named("Ben")), Some(named("Ania"))], "what a phone said counts after the song");
}

#[test]
fn with_nobody_known_a_microphone_switched_on_later_sings_too() {
    let mut floor = floor(&[]);
    floor.prepare(1, vec![], 1);
    assert!(floor.view().lanes.is_empty());
    floor.set_usable(&[1, 2]);
    assert_eq!(lanes(&floor), [(voice(1), Some(1), false), (voice(2), Some(2), false)]);
}

#[test]
fn a_renamed_singer_keeps_their_microphone_and_their_plan() {
    let mut floor = after_ola_and_ania(&[1, 2, 3]);
    floor.prepare(2, vec![sings(name("Ola")), sings(name("Ben"))], 1);
    floor.rename(&name("ola"), &name("Olga"));
    assert_eq!(floor.view().mics[0].holder, Some(named("Olga")));
    assert_eq!(lanes(&floor)[0], (named("Olga"), Some(1), false));
    floor.put_down(&name("Ania"));
    assert_eq!(floor.view().mics[1].holder, None, "Ania left: hers is on the table");
}

#[test]
fn an_answered_swap_stays_answered_when_the_plan_is_made_again() {
    let mut floor = after_ola_and_ania(&[1, 2, 3, 4]);
    floor.prepare(2, vec![sings(name("Ben"))], 1);
    // Ben was to take 3, and a voice is heard in 4
    assert!(matches!(floor.hear(&held(4)), Some(Heard::Swapped(_))));
    let mut check = floor.check().unwrap().clone();
    assert!(check.confirm(&name("Ben")));
    floor.set_check(check);
    floor.set_usable(&[1, 2, 4]);
    assert_eq!(floor.check().unwrap().swaps().count(), 0, "Ben said it is his");
    assert_eq!(lanes(&floor), [(named("Ben"), Some(4), true)]);
}

#[test]
fn whoever_left_is_not_expected_in_the_next_song() {
    let mut floor = after_ola_and_ania(&[1, 2, 3]);
    floor.prepare(2, vec![], 1);
    assert_eq!(lanes(&floor).len(), 2);
    floor.put_down(&name("Ania"));
    floor.prepare(2, vec![], 1);
    assert_eq!(lanes(&floor), [(named("Ola"), Some(1), false)]);
}

#[test]
fn whoever_leaves_during_a_song_sings_it_to_the_end_and_is_off_afterwards() {
    let mut floor = after_ola_and_ania(&[1, 2, 3]);
    floor.prepare(2, vec![sings(name("Ola")), sings(name("Ania"))], 1);
    floor.start();
    floor.put_down(&name("Ania"));
    assert_eq!(floor.view().lanes.len(), 2, "the song goes on");
    floor.ended();
    let holders: Vec<_> = floor.view().mics.into_iter().map(|mic| mic.holder).collect();
    assert_eq!(holders[..2], [Some(named("Ola")), None]);
    floor.prepare(3, vec![], 1);
    assert_eq!(lanes(&floor), [(named("Ola"), Some(1), false)]);
}

#[test]
fn after_the_evening_nobody_holds_a_microphone() {
    let mut floor = after_ola_and_ania(&[1, 2]);
    floor.end_evening();
    assert!(floor.view().mics.iter().all(|mic| mic.holder.is_none()));
    floor.prepare(2, vec![], 1);
    assert_eq!(lanes(&floor), [(voice(1), Some(1), false), (voice(2), Some(2), false)], "as on the first evening");
}

#[test]
fn a_new_evening_gives_out_the_first_microphone_first() {
    let mut floor = floor(&[1, 2]);
    for key in [1, 2] {
        floor.prepare(key, vec![sings(name("Ola"))], 1);
        assert_eq!(lanes(&floor), [(named("Ola"), Some(1), false)]);
        floor.start();
        floor.ended();
        floor.end_evening();
    }
}

#[test]
fn a_fifth_microphone_is_there_once_it_was_added_and_all_eight_sing() {
    let mut floor = floor(&[1, 2, 3, 4]);
    assert_eq!(floor.view().mics.len(), 4);
    floor.set_slots(&(1..=8).collect::<Vec<_>>());
    floor.set_usable(&(1..=8).collect::<Vec<_>>());
    floor.prepare(1, vec![], 2);
    let planned: Vec<_> = floor.view().lanes.iter().map(|take| (take.mic, take.voice)).collect();
    let expected: Vec<_> = (1..=8).map(|mic| (Some(mic), Some((mic as u32 - 1) % 2))).collect();
    assert_eq!(planned, expected, "nobody chose the voices of the duet: in turn");
    (1..=8).for_each(|mic| {
        assert!(!floor.may_start());
        floor.hear(&held(mic));
    });
    assert!(floor.may_start());
    assert_eq!(floor.start().iter().map(|lane| lane.mic).collect::<Vec<_>>(), (1..=8).collect::<Vec<_>>());
}

#[test]
fn a_microphone_removed_during_a_song_is_sung_into_to_its_end() {
    let mut floor = floor(&[1]);
    floor.set_slots(&[1, 2, 3, 4, 5]);
    floor.set_usable(&[1, 5]);
    floor.prepare(1, vec![], 1);
    floor.start();
    floor.set_slots(&[1, 2, 3, 4]);
    assert_eq!((floor.view().mics.len(), floor.view().lanes.len()), (5, 2));
    floor.ended();
    floor.set_slots(&[1, 2, 3, 4]);
    assert_eq!(floor.view().mics.len(), 4);
}
