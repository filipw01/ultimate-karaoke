use chrono::TimeDelta;
use uk_core::playback::PlaybackState::{self, *};
use uk_core::playback::{PARTY_PAUSE, PlayButton, keep_screens_awake, skip_target, sung_through};

#[track_caller]
fn assert_rule(rule: impl Fn(PlaybackState) -> bool, rows: &[(PlaybackState, bool)]) {
    for &(state, expected) in rows {
        assert_eq!(expected, rule(state), "{state:?}");
    }
}

#[test]
fn background_music_only_between_songs() {
    assert_rule(
        PlaybackState::can_play_background_music,
        &[(Idle, true), (Loaded, true), (Score, true), (Preview, false), (Countdown, false), (Playing, false), (Paused, false)],
    );
}

#[test]
fn can_home() {
    assert_rule(
        PlaybackState::can_home,
        &[
            (Preview, true),
            (Score, true),
            (Loaded, false), // already the home view
            (Idle, false),
            (Countdown, false), // a running song is stopped with Stop, never by Home
            (Playing, false),
            (Paused, false),
        ],
    );
}

#[test]
fn can_play_with_beamer() {
    assert_rule(
        |s| s.can_play(true),
        &[
            (Loaded, true),
            (Preview, true),
            (Score, true), // replay the same song after Stop
            (Idle, false),
            (Countdown, false),
            (Playing, false),
            (Paused, false),
        ],
    );
}

#[test]
fn can_play_no_beamer_is_false() {
    assert!(!Loaded.can_play(false));
}

#[test]
fn can_get_ready() {
    assert_rule(|s| s.can_get_ready(true), &[(Loaded, true), (Score, true), (Preview, false), (Playing, false)]);
}

#[test]
fn can_stop() {
    assert_rule(PlaybackState::can_stop, &[(Countdown, true), (Playing, true), (Paused, true), (Score, false), (Loaded, false)]);
}

#[test]
fn dj_mic_allowed() {
    assert_rule(
        PlaybackState::dj_mic_allowed,
        &[
            (Idle, true),
            (Loaded, true),
            (Preview, true), // "Get ready": announce the next singers
            (Score, true),
            (Countdown, false), // the singers' mics take over
            (Playing, false),
            (Paused, false),
        ],
    );
}

#[test]
fn play_button_for() {
    for (state, expected) in [
        (Loaded, PlayButton::Play),
        (Preview, PlayButton::Play),
        (Score, PlayButton::Play),
        (Countdown, PlayButton::Play), // not pause yet: the song has not started
        (Playing, PlayButton::Pause),
        (Paused, PlayButton::Resume),
        (Idle, PlayButton::Play),
    ] {
        assert_eq!(expected, state.play_button(), "{state:?}");
    }
}

#[test]
fn play_button_enabled() {
    assert_rule(
        |s| s.play_button_enabled(true),
        &[(Countdown, false), (Idle, false), (Playing, true), (Paused, true), (Loaded, true)],
    );
}

/// Not in C#, where the transitions are in the app's `PlaybackService`: every arrow of the state diagram in Ultrastar
/// DJ's docs/03-game-engine.md, and nothing else.
#[test]
fn transitions_are_those_of_the_diagram() {
    use uk_core::playback::PlaybackEvent::{self, *};
    const STATES: [PlaybackState; 7] = [Idle, Loaded, Preview, Countdown, Playing, Paused, Score];
    const ARROWS: &[(PlaybackEvent, PlaybackState, &[PlaybackState])] = &[
        (SongLoaded, Loaded, &[Idle, Loaded, Preview, Score]),
        (SongUnloaded, Idle, &[Idle, Loaded, Preview, Score]),
        (Home, Loaded, &[Preview, Score]),
        (GetReady, Preview, &[Loaded, Score]),
        (Play, Countdown, &[Loaded, Preview, Score]),
        (CountdownDone, Playing, &[Countdown]),
        (CountdownCancelled, Loaded, &[Countdown]),
        (Pause, Paused, &[Playing]),
        (Resume, Playing, &[Paused]),
        (Stop, Score, &[Countdown, Playing, Paused]),
    ];
    for &(event, next, from) in ARROWS {
        for state in STATES {
            let expected = from.contains(&state).then_some(next);
            assert_eq!(expected, state.after(event, true), "{state:?} + {event:?}");
        }
    }

    assert_eq!(None, Loaded.after(Play, false));
    assert_eq!(None, Loaded.after(GetReady, false));
    assert_eq!(Some(Score), Playing.after(Stop, false)); // the last beamer closed
}

#[test]
fn can_skip() {
    assert_rule(
        PlaybackState::can_skip,
        &[
            (Playing, true),
            (Paused, true),
            (Countdown, false), // nothing plays yet
            (Loaded, false),
            (Preview, false),
            (Score, false),
            (Idle, false),
        ],
    );
}

#[test]
fn skip_target_forward_only() {
    assert_eq!(Some(40.0), skip_target(30.0, 40.0, 200.0)); // +10 s
    assert_eq!(Some(200.0), skip_target(195.0, 205.0, 200.0)); // past the end: to the end, the song finishes
    assert_eq!(None, skip_target(30.0, 30.5, 200.0)); // a slip on the progress line
    assert_eq!(None, skip_target(30.0, 20.0, 200.0)); // never backwards: notes already scored would be sung again
    assert_eq!(None, skip_target(200.0, 210.0, 200.0)); // already at the end
    assert_eq!(None, skip_target(30.0, f64::NAN, 200.0)); // not in C#
}

#[test]
fn sung_through_to_the_end_of_the_media_or_the_last_note() {
    const LAST_NOTE_END_SEC: f64 = 180.0;
    for (before, reached_end, position_sec, expected) in [
        (Playing, true, 100.0, true),  // reached #END or the end of the media
        (Playing, true, 50.0, true),   // a media shorter than its notes still ended by itself
        (Playing, false, 181.5, true), // the DJ stopped during the outro, after the last note
        (Paused, false, 180.0, true),
        (Playing, false, 90.0, false), // broken off in the middle
        (Paused, false, 120.0, false),
        (Countdown, false, 0.0, false), // stopped before it started
    ] {
        assert_eq!(
            expected,
            sung_through(before, reached_end, position_sec, LAST_NOTE_END_SEC, false),
            "{before:?} {position_sec}"
        );
    }
}

#[test]
fn sung_through_not_when_the_dj_jumped_over_notes() {
    assert!(!sung_through(Playing, true, 200.0, 180.0, true));
}

#[test]
fn keep_screens_awake_song_running_even_without_a_screen_however_long() {
    for state in [Countdown, Playing, Paused] {
        assert!(keep_screens_awake(state, false, false, TimeDelta::hours(5)), "{state:?}");
    }
}

#[test]
fn keep_screens_awake_between_songs_while_the_singers_have_a_screen() {
    for state in [Idle, Loaded, Preview, Score] {
        assert!(keep_screens_awake(state, true, false, TimeDelta::hours(5)), "{state:?}");
        assert!(!keep_screens_awake(state, false, false, TimeDelta::zero()), "{state:?}");
    }
}

#[test]
fn keep_screens_awake_single_screen_between_songs_until_the_party_pauses() {
    for state in [Idle, Loaded, Score] {
        assert!(keep_screens_awake(state, false, true, TimeDelta::zero()), "{state:?}");
        assert!(keep_screens_awake(state, false, true, PARTY_PAUSE - TimeDelta::seconds(1)), "{state:?}");
        assert!(!keep_screens_awake(state, false, true, PARTY_PAUSE), "{state:?}");
    }
}
