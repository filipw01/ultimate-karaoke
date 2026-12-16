use uk_core::playback::PlayButton;
use uk_core::playback::PlaybackState::{self, *};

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
