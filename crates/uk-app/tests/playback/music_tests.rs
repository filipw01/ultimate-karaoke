use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::Duration;

use uk_app::playback::Music;
use uk_core::playback::PlaybackState;
use uk_core::songs::Song;
use uk_media::MediaState;

use crate::party::{Party, party, song, wait_for};

struct Setup {
    music: Music,
    library: Arc<Mutex<Vec<Song>>>,
    is_measuring: Arc<AtomicBool>,
    party: Party,
    /// How often the page was told to look again.
    news: Arc<AtomicUsize>,
}

fn setup(songs: &[&str]) -> Setup {
    let party = party();
    let library = Arc::new(Mutex::new(songs.iter().map(|name| song(name)).collect::<Vec<_>>()));
    let is_measuring = Arc::new(AtomicBool::new(false));
    let (measuring, offered) = (is_measuring.clone(), library.clone());
    let (asks, songs) = (move || measuring.load(SeqCst), move || offered.lock().unwrap().clone());
    let news = Arc::new(AtomicUsize::new(0));
    let count = news.clone();
    let music = Music::start(&party.media, &party.playback, true, asks, songs, move || {
        count.fetch_add(1, SeqCst);
    });
    Setup { music, library, is_measuring, party, news }
}

impl Setup {
    fn heard(&self) -> Option<String> {
        self.music.view().song.map(|song| song.title)
    }

    fn wait_for_music(&self) -> String {
        wait_for("music", || self.heard().is_some());
        assert_eq!(self.party.factory.player("background-audio").get().state, MediaState::Playing);
        self.heard().unwrap()
    }

    fn wait_for_silence(&self) {
        wait_for("silence", || self.heard().is_none());
        // And it stays.
        sleep(Duration::from_millis(250));
        assert_eq!(self.heard(), None);
        assert!(!self.party.factory.names().contains(&"background-audio".to_owned()));
    }
}

#[test]
fn it_plays_between_the_songs_only() {
    let setup = setup(&["one"]);
    setup.wait_for_music();
    setup.party.load(&song("sung"));
    setup.wait_for_music();

    setup.party.stage.play();
    setup.wait_for_silence();
    setup.party.pass_sec(4.0);
    setup.party.stage.stop();

    assert_eq!(setup.party.state(), PlaybackState::Score);
    setup.wait_for_music();
}

#[test]
fn the_editor_and_the_desk_have_it_stop() {
    let setup = setup(&["one"]);
    setup.wait_for_music();

    let preview = setup.party.playback.preview();
    preview.load_video("abcdefghijk", &crate::preview_tests::youtube_that_says("?"), false).unwrap();
    setup.wait_for_silence();
    preview.toggle();
    setup.wait_for_music();

    setup.is_measuring.store(true, SeqCst);
    setup.wait_for_silence();
    setup.is_measuring.store(false, SeqCst);
    setup.wait_for_music();

    let hold = setup.music.hold();
    assert_ne!(setup.party.factory.names().first().map(|_| setup.party.media.music.state()), Some(MediaState::Playing));
    setup.wait_for_silence();
    drop(hold);
    setup.wait_for_music();

    setup.music.set_enabled(false);
    setup.wait_for_silence();
}

#[test]
fn another_song_follows_and_never_the_same_twice() {
    let setup = setup(&["one", "two", "sung"]);
    setup.party.load(&song("sung"));
    let mut last = setup.wait_for_music();
    for round in 0..6 {
        if round % 2 == 0 {
            setup.music.skip();
        } else {
            setup.party.factory.player("background-audio").ends();
        }
        wait_for("another song", || setup.heard().is_some_and(|now| now != last));
        last = setup.heard().unwrap();
        // The one on stage is for the singers; before it was loaded it may have been played.
        assert!(round == 0 || last != "sung");
    }
}

#[test]
fn between_two_songs_the_title_never_goes() {
    let setup = setup(&["one", "two"]);
    let first = setup.wait_for_music();
    let news = setup.news.load(SeqCst);

    setup.music.skip();
    wait_for("another song", || setup.heard().is_some_and(|now| now != first));

    sleep(Duration::from_millis(100));
    assert_eq!(setup.news.load(SeqCst), news + 1, "one title after the other, nothing between them");
}

#[test]
fn what_does_not_play_is_left_out_until_the_library_changes() {
    let setup = setup(&["broken 1", "broken 2"]);
    wait_for("two tries", || setup.party.factory.made() == 2);
    sleep(Duration::from_millis(250));
    assert_eq!((setup.party.factory.made(), setup.heard()), (2, None));

    setup.library.lock().unwrap().push(song("good"));
    setup.music.library_changed();
    assert_eq!(setup.wait_for_music(), "good");

    // Its drive was pulled.
    setup.library.lock().unwrap().clear();
    setup.music.library_changed();
    setup.wait_for_silence();
}

#[test]
fn a_video_is_heard_and_a_song_from_usdb_is_not() {
    let film = Song { audio_path: None, video_path: Some("/songs/film.mp4".into()), ..song("film") };
    let setup = setup(&[]);
    *setup.library.lock().unwrap() = vec![Song { usdb_id: Some(7), ..song("online") }, film];
    setup.music.library_changed();

    assert_eq!(setup.wait_for_music(), "film");
    assert_eq!(setup.party.factory.names(), ["background-audio"]);
}

#[test]
fn closing_it_leaves_no_player() {
    let setup = setup(&["one"]);
    setup.wait_for_music();

    drop(setup.music);

    setup.party.assert_empty();
}
