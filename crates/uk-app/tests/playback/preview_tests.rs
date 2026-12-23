use std::sync::Arc;
use std::time::SystemTime;

use uk_app::playback::{LoadError, PlaybackEvent, Problem};
use uk_core::songs::Song;
use uk_media::Cancel;
use uk_media::youtube::{YouTubeResolver, YtDlpAnswer};

use crate::party::party;

#[test]
fn it_pauses_seeks_and_closes() {
    let party = party();
    let preview = party.playback.preview();
    preview.load_video("abcdefghijk", &crate::preview_tests::youtube_that_says("?"), false).unwrap();

    assert!(party.events.lock().unwrap().contains(&PlaybackEvent::PreviewChanged));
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
fn a_song_of_the_library_is_listened_to_until_another_or_its_end() {
    let party = party();
    let preview = party.playback.preview();
    let song = |id: &str| Song { id: id.into(), youtube_id: Some("abcdefghijk".into()), ..Song::default() };

    preview.listen(&song("a"), || Ok(song("a"))).unwrap();
    assert_eq!((preview.view().song_id.as_deref(), preview.view().is_playing), (Some("a"), true));
    let refused = preview.listen(&song("b"), || Err(Problem::passing("its drive is away")));
    assert_eq!(why(refused), "its drive is away");
    assert_eq!(preview.view().song_id, None, "nothing of the one before goes on");
    party.assert_empty();
}

/// The players of these tests ask for nothing; this is what YouTube would say to a lookup.
pub(crate) fn youtube_that_says(error: &'static str) -> YouTubeResolver {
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
    assert!(party.factory.player("editor-audio").get().source.contains("abcdefghijk"));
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
