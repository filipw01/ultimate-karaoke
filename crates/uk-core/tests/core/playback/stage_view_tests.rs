use uk_core::playback::PlaybackState::*;
use uk_core::playback::StageLayer;

#[test]
fn beamer() {
    for (state, has_video, expected) in [
        (Idle, false, StageLayer::None),
        (Loaded, true, StageLayer::None), // start view
        (Preview, true, StageLayer::BlurredPicture),
        (Preview, false, StageLayer::BlurredPicture),
        (Countdown, true, StageLayer::Picture), // video only starts at "go"
        (Playing, true, StageLayer::Video),     // cases 2, 3, 4, 6
        (Paused, true, StageLayer::Video),
        (Playing, false, StageLayer::Backdrop), // cases 1, 5: background / cover, sharp and dimmed
        (Score, true, StageLayer::BlurredPicture),
    ] {
        assert_eq!(expected, StageLayer::on_beamer(state, has_video), "{state:?}, video: {has_video}");
    }
}

#[test]
fn game_player_box() {
    for (state, has_video, expected) in [
        (Idle, false, StageLayer::None),
        (Loaded, true, StageLayer::Picture),
        (Preview, true, StageLayer::Picture),
        (Countdown, true, StageLayer::Picture),
        (Playing, true, StageLayer::Video),
        (Playing, false, StageLayer::Backdrop),
        (Score, true, StageLayer::Picture),
    ] {
        assert_eq!(expected, StageLayer::in_game_player_box(state, has_video), "{state:?}, video: {has_video}");
    }
}

#[test]
fn game_player_box_while_playing_matches_beamer() {
    for has_video in [true, false] {
        assert_eq!(StageLayer::on_beamer(Playing, has_video), StageLayer::in_game_player_box(Playing, has_video));
    }
}
