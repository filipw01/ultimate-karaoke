use std::sync::mpsc::channel;
use std::thread;

use uk_app::playback::{LoadError, PlaybackEvent, Problem};
use uk_core::playback::PlaybackState;
use uk_core::songs::Song;
use uk_media::MediaState;

use crate::party::{Party, party, song, wait_for};

fn failure(party: &Party, song: &Song) -> Problem {
    match party.playback.load(song, || Ok(song.clone())) {
        Err(LoadError::Failed(problem)) => problem,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_loaded_song_is_on_stage() {
    let party = party();
    let (row, whole) = (Song { notes: None, ..song("one") }, song("one"));

    let seen_while_loading = std::cell::Cell::new(false);
    let loaded = party.playback.load(&row, || {
        seen_while_loading.set(party.playback.view().is_loading && party.playback.song().as_ref() == Some(&row));
        Ok(whole.clone())
    });

    assert_eq!(loaded, Ok(()));
    assert!(seen_while_loading.get());
    assert_eq!(party.state(), PlaybackState::Loaded);
    assert_eq!(party.playback.song(), Some(whole));
    assert_eq!(party.factory.player("game-audio").get().state, MediaState::Ready);
    assert!(!party.playback.view().is_loading);
    assert!(party.events.lock().unwrap().contains(&PlaybackEvent::Changed));
}

#[test]
fn what_is_wrong_with_a_song_is_told_and_nothing_stays() {
    let party = party();
    party.load(&song("before"));

    let wrong = Problem::of_the_song("Song has no notes.");
    assert_eq!(party.playback.load(&song("one"), || Err(wrong.clone())), Err(LoadError::Failed(wrong)));

    party.assert_empty();
}

#[test]
fn a_song_without_notes_does_not_get_on_stage() {
    let party = party();

    let problem = failure(&party, &Song { notes: Some(vec![]), ..song("one") });

    assert!(problem.is_of_the_song);
    party.assert_empty();
}

#[test]
fn a_file_that_does_not_play_is_the_songs_problem() {
    let party = party();

    let problem = failure(&party, &song("broken"));

    assert!(problem.is_of_the_song);
    let details = problem.details.unwrap();
    assert!(details.starts_with("Media: ") && details.contains("broken.mp3 is broken"), "{details}");
    party.assert_empty();
}

#[test]
fn a_drive_that_was_pulled_is_not_the_songs_problem() {
    let party = party();
    *party.unplugged.lock().unwrap() = Some("Party".into());

    let problem = failure(&party, &song("broken"));

    assert_eq!(problem.reasons, ["The drive with this song was removed (Party)."]);
    assert!(!problem.is_of_the_song && problem.details.is_some());
}

#[test]
fn a_failure_of_youtube_that_nobody_knows_may_be_cured_by_a_newer_yt_dlp() {
    let party = party();
    let online = Song { audio_path: None, youtube_id: Some("broken12345".into()), ..song("one") };

    let problem = failure(&party, &online);

    assert!(problem.yt_dlp_may_help && !problem.is_of_the_song);
}

#[test]
fn a_load_can_be_stopped() {
    let party = party();
    let slow = song("slow");

    thread::scope(|scope| {
        let load = scope.spawn(|| party.playback.load(&slow, || Ok(slow.clone())));
        wait_for("the player to load", || !party.factory.names().is_empty());
        party.playback.cancel_load();
        assert_eq!(load.join().unwrap(), Err(LoadError::Cancelled));
    });

    party.assert_empty();
}

#[test]
fn the_newest_wish_wins_while_the_player_loads() {
    let party = party();
    let slow = song("slow");

    thread::scope(|scope| {
        let load = scope.spawn(|| party.playback.load(&slow, || Ok(slow.clone())));
        wait_for("the player to load", || !party.factory.names().is_empty());
        party.load(&song("two"));
        assert_eq!(load.join().unwrap(), Err(LoadError::Cancelled));
    });

    assert_eq!(party.playback.song(), Some(song("two")));
    assert_eq!(party.state(), PlaybackState::Loaded);
}

/// The server answers the first wish when the second song is there already.
#[test]
fn the_newest_wish_wins_while_the_song_is_fetched() {
    for answer in [Ok(song("one")), Err(Problem::passing("no connection"))] {
        let party = party();
        let (answer_now, wait) = channel();
        let (asked, is_asked) = channel();

        thread::scope(|scope| {
            let load = scope.spawn(|| {
                party.playback.load(&song("one"), move || {
                    asked.send(()).unwrap();
                    wait.recv().unwrap();
                    answer
                })
            });
            is_asked.recv().unwrap();
            party.load(&song("two"));
            answer_now.send(()).unwrap();
            assert_eq!(load.join().unwrap(), Err(LoadError::Cancelled));
        });

        assert_eq!(party.playback.song(), Some(song("two")));
        assert_eq!(party.state(), PlaybackState::Loaded);
        assert_eq!(party.factory.player("game-audio").get().source, "two.mp3");
    }
}

#[test]
fn a_song_that_is_sung_is_in_the_way() {
    let party = party();
    party.load(&song("one"));
    party.sing();

    let refused = failure(&party, &song("two"));

    assert_eq!(refused.reasons, ["Not while a song is running"]);
    assert!(party.playback.unload().is_err());
    assert_eq!(party.playback.song(), Some(song("one")));
    let player = party.factory.player("game-audio").get();
    assert_eq!((player.state, player.source.as_str()), (MediaState::Playing, "one.mp3"));
    // It is whole: it can be sung again.
    party.factory.player("game-audio").ends();
    wait_for("the scores", || party.state() == PlaybackState::Score);
    party.sing();
}

#[test]
fn at_its_end_come_the_scores_and_then_the_file_is_loaded_again() {
    let party = party();
    party.load(&Song { start_sec: Some(3.0), ..song("one") });
    party.sing();
    assert_eq!(party.factory.made(), 1);

    party.factory.player("game-audio").ends();
    wait_for("the scores", || party.state() == PlaybackState::Score);
    party.sing();

    assert_eq!(party.factory.made(), 2);
    let player = party.factory.player("game-audio").get();
    assert_eq!((player.state, player.position), (MediaState::Playing, 3.0));
}

#[test]
fn stopped_in_the_middle_it_goes_back_to_where_it_began() {
    let party = party();
    party.load(&Song { start_sec: Some(3.0), ..song("one") });
    party.sing();
    assert!(party.stage.skip_to(50.0));

    party.stage.stop();
    assert_eq!(party.state(), PlaybackState::Score);
    party.sing();

    assert_eq!(party.factory.made(), 1);
    assert_eq!(party.factory.player("game-audio").get().position, 3.0);
}

#[test]
fn a_song_that_breaks_off_ends_with_the_scores_and_says_why() {
    let party = party();
    party.load(&song("one"));
    party.sing();

    party.factory.player("game-audio").breaks("the disk is gone");
    wait_for("the message", || !party.stopped().is_empty());

    assert_eq!(party.state(), PlaybackState::Score);
    let (title, problem) = party.stopped().remove(0);
    assert_eq!(title, "Playback stopped");
    assert!(problem.details.unwrap().contains("the disk is gone"));
}

#[test]
fn a_song_that_breaks_while_counting_down_has_no_scores() {
    let party = party();
    party.load(&song("one"));
    party.stage.play();
    party.pass_sec(1.0);

    party.factory.player("game-audio").breaks("the disk is gone");
    wait_for("the message", || !party.stopped().is_empty());

    assert!(!party.state().can_stop() && party.state() != PlaybackState::Score, "{:?}", party.state());
}

#[test]
fn both_tracks_play_and_the_faders_stay_from_song_to_song() {
    let party = party();
    let stems = |name: &str| Song {
        vocals_path: Some(format!("/songs/{name} voc.mp3")),
        instrumental_path: Some(format!("/songs/{name} ins.mp3")),
        ..song(name)
    };
    let view = party.playback.view();
    assert_eq!((view.vocals_gain, view.instrumental_gain), (1.0, 1.0), "before any song, as a phone shows it");
    party.load(&stems("one"));
    let view = party.playback.view();
    assert_eq!((view.has_separate_tracks, view.vocals_gain, view.instrumental_gain), (true, 1.0, 1.0));
    let player = party.factory.player("game-audio").get();
    assert_eq!(player.mix, (1.0, 1.0), "the song as it was recorded");
    assert_eq!((player.source.as_str(), player.options.second_audio), ("one voc.mp3", Some("/songs/one ins.mp3".into())));

    party.playback.set_track_gains(0.25, 0.75);
    party.load(&song("plain"));
    assert!(!party.playback.view().has_separate_tracks);
    party.playback.set_track_gains(1.0, 1.0);
    party.load(&stems("two"));

    let view = party.playback.view();
    assert_eq!((view.vocals_gain, view.instrumental_gain), (0.25, 0.75));
    assert_eq!(party.factory.player("game-audio").get().mix, (0.25, 0.75));
}

#[test]
fn a_single_stem_plays_like_any_file() {
    let party = party();
    let stems = |audio: Option<&str>, vocals: Option<&str>, instrumental: Option<&str>| {
        let path = |p: Option<&str>| p.map(Into::into);
        party.load(&Song {
            audio_path: path(audio),
            vocals_path: path(vocals),
            instrumental_path: path(instrumental),
            ..song("one")
        });
        assert!(!party.playback.view().has_separate_tracks);
        party.factory.player("game-audio").get().source
    };

    assert_eq!(stems(Some("/mix"), Some("/voc"), None), "voc");
    assert_eq!(stems(Some("/mix"), None, Some("/ins")), "mix");
    assert_eq!(stems(None, None, Some("/ins")), "ins");
}

#[test]
fn the_displays_hear_when_the_video_is_there() {
    let party = party();
    let film = Song { video_path: Some("/songs/one.mp4".into()), cover_path: Some("/songs/one.jpg".into()), ..song("one") };
    party.load(&film);
    assert!(!party.has_video());

    party.factory.player("game-picture").shows_a_frame();
    wait_for("the video", || party.has_video());

    party.load(&Song { cover_path: Some("/songs/two.jpg".into()), ..song("two") });
    assert!(!party.has_video());
    assert_eq!(party.playback.view().backdrop, Some("/songs/two.jpg".into()));
}

#[test]
fn unloading_leaves_nothing() {
    let party = party();
    party.load(&song("one"));

    assert_eq!(party.playback.unload(), Ok(()));

    party.assert_empty();
}

#[test]
fn closing_leaves_no_player_in_any_state() {
    for step in 0..4 {
        let party = party();
        party.playback.preview().load_video("abcdefghijk", &crate::preview_tests::youtube_that_says("?"), false).unwrap();
        party.load(&song("one"));
        match step {
            0 => {}
            1 => party.stage.play(),
            2 => party.sing(),
            _ => {
                party.sing();
                party.stage.pause();
            }
        }
        let factory = party.factory.clone();
        assert_eq!(factory.players().len(), 1, "loading a song closes the editor stream");

        drop(party.playback);

        assert_eq!(factory.names(), Vec::<String>::new(), "step {step}");
    }
}
