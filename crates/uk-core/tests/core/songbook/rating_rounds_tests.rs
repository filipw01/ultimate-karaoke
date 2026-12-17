use std::cell::Cell;

use uk_core::playback::PlaybackState::{self, Countdown, Idle, Loaded, Playing, Preview, Score};
use uk_core::songbook::RatingRounds;
use uk_core::songs::Song;

fn song(usdb_id: i32) -> Song {
    Song { id: format!("usdb::{usdb_id}"), source_id: "usdb".into(), usdb_id: Some(usdb_id), ..Song::default() }
}

thread_local!(static IDS: Cell<u32> = const { Cell::new(0) });

fn follow(rounds: &mut RatingRounds, state: PlaybackState, sung_through: bool, song: Option<&Song>) -> bool {
    rounds.follow(state, sung_through, song, || IDS.with(|last| last.replace(last.get() + 1).to_string()))
}

/// The first song.
fn sung_through() -> RatingRounds {
    let mut rounds = RatingRounds::default();
    assert!(follow(&mut rounds, Score, true, Some(&song(1))));
    rounds
}

#[test]
fn follow_sung_through_opens_a_round_for_the_song() {
    let rounds = sung_through();

    assert_eq!(song(1), rounds.open().unwrap().song);
    assert!(rounds.accepts("usdb::1"));
    assert!(!rounds.accepts("usdb::2"));
}

#[test]
fn follow_stopped_in_the_middle_opens_none() {
    let mut rounds = RatingRounds::default();

    assert!(!follow(&mut rounds, Score, false, Some(&song(1))));

    assert_eq!(None, rounds.open());
    assert!(!rounds.accepts("usdb::1"));
}

#[test]
fn follow_between_songs_round_stays_open() {
    // The song was taken off the stage, the next one loaded, its "Get ready" screen: guests rate while the singers get ready.
    for state in [Idle, Loaded, Preview] {
        let mut rounds = sung_through();
        assert!(!follow(&mut rounds, state, false, Some(&song(2))));
        assert!(rounds.accepts("usdb::1"), "{state:?}");
    }
}

#[test]
fn follow_next_song_starts_closes_the_round() {
    for state in [Countdown, Playing] {
        let mut rounds = sung_through();
        assert!(follow(&mut rounds, state, false, Some(&song(2))));
        assert_eq!(None, rounds.open());
        assert!(!rounds.accepts("usdb::1"), "{state:?}");
    }
}

#[test]
fn follow_same_song_sung_again_is_a_new_round() {
    // A phone remembers the round it closed: a new performance must show the card again.
    let mut rounds = sung_through();
    let first = rounds.open().unwrap().id.clone();

    follow(&mut rounds, Countdown, false, Some(&song(1)));
    follow(&mut rounds, Playing, false, Some(&song(1)));
    follow(&mut rounds, Score, true, Some(&song(1)));

    assert_ne!(first, rounds.open().unwrap().id);
}

#[test]
fn follow_no_song_opens_none() {
    assert!(!follow(&mut RatingRounds::default(), Score, true, None));
}
