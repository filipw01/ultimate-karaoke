use std::sync::{Arc, Mutex};

use uk_app::playback::Screen;
use uk_core::songs::Song;
use uk_media::Frame;

use crate::party::{party, song};

#[derive(Clone, Default)]
struct Window(Arc<Mutex<Vec<&'static str>>>);

impl Window {
    fn saw(&self) -> Vec<&'static str> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

impl Screen for Window {
    fn show(&self, _: &Arc<Frame>) {
        self.0.lock().unwrap().push("frame");
    }
    fn clear(&self) {
        self.0.lock().unwrap().push("nothing");
    }
}

#[test]
fn a_window_sees_the_pictures_of_every_song_until_it_closes() {
    let party = party();
    let film = |name: &str| Song { video_path: Some(format!("/songs/{name}.mp4")), ..song(name) };
    let (first, late) = (Window::default(), Window::default());
    let pass = party.playback.show_on(first.clone());
    party.load(&film("one"));
    first.saw();

    party.factory.player("game-picture").shows_a_frame();
    assert_eq!(first.saw(), ["frame"]);

    // Opened while the video stands still.
    let _late_pass = party.playback.show_on(late.clone());
    assert_eq!(late.saw(), ["frame"]);

    party.load(&film("two"));
    assert_eq!(first.saw().first(), Some(&"nothing"));
    party.factory.player("game-picture").shows_a_frame();
    assert_eq!(first.saw(), ["frame"]);

    drop(pass);
    party.factory.player("game-picture").shows_a_frame();
    assert_eq!(first.saw(), Vec::<&str>::new());
    assert_eq!(late.saw().last(), Some(&"frame"));
}

#[test]
fn the_previews_picture_is_its_own() {
    let party = party();
    let film = Song { video_path: Some("/songs/one.mp4".into()), ..song("one") };
    let (hall, booth) = (Window::default(), Window::default());
    let _hall = party.playback.show_on(hall.clone());
    let _booth = party.playback.preview().show_on(booth.clone());

    party.playback.preview().load(&film, || Ok(film.clone())).unwrap();
    booth.saw();
    party.factory.player("preview-picture").shows_a_frame();

    assert_eq!((hall.saw(), booth.saw()), (vec![], vec!["frame"]));
}
