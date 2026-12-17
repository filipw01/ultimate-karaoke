use uk_app::playback::{LoadError, PlaybackEvent};
use uk_core::songs::Song;
use uk_media::MediaState;

use crate::party::{party, song};

#[test]
fn it_plays_the_whole_song_at_once_and_not_for_the_singers() {
    let party = party();
    let preview = party.playback.preview();
    let cut = Song { start_sec: Some(10.0), end_ms: Some(60_000.0), ..song("one") };

    preview.load(&cut, || Ok(cut.clone())).unwrap();

    assert_eq!(party.factory.names(), ["preview-audio"]);
    let player = party.factory.player("preview-audio").get();
    assert_eq!((player.state, player.options.start_sec, player.options.end_sec), (MediaState::Playing, 0.0, None));
    let view = preview.view();
    assert_eq!((view.song_id, view.is_loading, view.is_playing, view.length_sec), (Some(cut.id), false, true, 180.0));
    assert!(party.events.lock().unwrap().contains(&PlaybackEvent::PreviewChanged));
    assert_eq!(party.playback.song(), None);
}

#[test]
fn it_pauses_seeks_and_closes() {
    let party = party();
    let preview = party.playback.preview();
    preview.load(&song("one"), || Ok(song("one"))).unwrap();

    preview.toggle();
    assert!(!preview.view().is_playing);
    preview.seek(42.0);
    assert_eq!(preview.view().position_sec, 42.0);
    preview.toggle();
    assert!(preview.view().is_playing);

    preview.close();
    assert_eq!(preview.view().song_id, None);
    party.assert_empty();
}

#[test]
fn only_stems_are_heard_too() {
    let party = party();
    let stems =
        Song { audio_path: None, vocals_path: Some("/voc".into()), instrumental_path: Some("/ins".into()), ..song("one") };

    party.playback.preview().load(&stems, || Ok(stems.clone())).unwrap();

    assert_eq!(party.factory.player("preview-audio").get().source, "voc");
}

#[test]
fn a_song_that_fails_leaves_it_empty() {
    let party = party();
    let preview = party.playback.preview();

    let failed = preview.load(&song("broken"), || Ok(song("broken")));

    assert!(matches!(failed, Err(LoadError::Failed(problem)) if problem.is_of_the_song));
    assert_eq!(preview.view().song_id, None);
    party.assert_empty();
}
