use std::sync::Arc;
use std::time::SystemTime;

use uk_app::playback::{LoadError, PlaybackEvent};
use uk_core::songs::Song;
use uk_media::youtube::{YouTubeResolver, YtDlpAnswer};
use uk_media::{Cancel, MediaState};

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

/// The players of these tests ask for nothing; this is what YouTube would say to a lookup.
fn youtube_that_says(error: &'static str) -> YouTubeResolver {
    let answer = move |_: &[String]| Ok(YtDlpAnswer { stderr: error.into(), ..YtDlpAnswer::default() });
    YouTubeResolver::with(Arc::new(answer), SystemTime::now)
}

fn why(refused: Result<(), LoadError>) -> String {
    let Err(LoadError::Failed(problem)) = refused else { panic!("{refused:?}") };
    assert!(!problem.is_of_the_song);
    problem.reasons.join(" ")
}

#[test]
fn a_video_that_is_no_song_yet_plays_from_youtube() {
    let party = party();
    let preview = party.playback.preview();

    preview.load_video("abcdefghijk", &youtube_that_says("?"), false).unwrap();

    assert_eq!((preview.view().song_id.as_deref(), preview.view().is_playing), (Some("youtube::abcdefghijk"), true));
    assert!(party.factory.player("preview-audio").get().source.contains("abcdefghijk"));
}

#[test]
fn a_video_waits_while_the_stage_loads_and_after_ten_new_ones() {
    let party = party();
    let (preview, youtube) = (party.playback.preview(), youtube_that_says("?"));

    assert!(why(preview.load_video("abcdefghijk", &youtube, true)).contains("for the stage"));
    for _ in 0..10 {
        preview.load_video("abcdefghijk", &youtube, false).unwrap();
    }
    assert!(why(preview.load_video("abcdefghijk", &youtube, false)).contains("Too many"));
    assert_eq!(preview.view().song_id, None);
}

#[test]
fn while_youtube_pauses_it_says_so_itself() {
    let party = party();
    let youtube = youtube_that_says("ERROR: Sign in to confirm you're not a bot");
    assert!(youtube.resolve("abcdefghijk", &Cancel::default()).is_err());
    assert!(youtube.is_paused());

    // The resolver refuses it without asking; here the player does not ask the resolver.
    party.playback.preview().load_video("abcdefghijk", &youtube, true).unwrap();
}
