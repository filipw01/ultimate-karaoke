use serde_json::json;
use uk_store::documents::{Document, SongbookDocument};
use uk_store::{JsonSettingsStore, SidecarLocator};

use crate::app::{App, USDB, ids};

#[tokio::test]
async fn it_starts_with_the_app_if_the_host_wants_that() {
    let app = App::with(|document| document.auto_start = false);
    app.service.auto_start().await;
    assert!(!app.service.songbook().status().is_running);

    let app = App::with(|document| document.auto_start = true);
    app.service.auto_start().await;
    assert!(app.service.songbook().status().is_running);
    assert!(!app.news.lock().unwrap().is_empty(), "the windows hear of it");
    app.service.stop().await;
    assert!(!app.service.songbook().status().is_running);
}

#[tokio::test]
async fn the_screens_show_the_address_while_there_is_one() {
    let app = App::with(|document| document.pin_enabled = true);
    assert!(app.service.code().is_none(), "it is off");
    app.service.songbook().start().await;
    // A computer in no network has no address for guests
    let code = app.service.code();
    assert_eq!(app.service.songbook().guest_url().is_some(), code.is_some());
    if let Some(code) = code {
        assert_eq!(Some("1234"), code.pin.as_deref());
        app.service.songbook().set_pin_enabled(false);
        assert_eq!(None, app.service.code().unwrap().pin);
    }
}

#[tokio::test]
async fn the_panels_switches_are_kept() {
    let app = App::started().await;
    app.service.songbook().set_requests_open(false);
    assert!(SongbookDocument::load(&JsonSettingsStore::new(app.folder.path())).requests_closed);
    assert_eq!("closed", app.ask_for("abba", "Anna").await.1["message"]);
}

/// Everything that is logged here, before anything is masked.
struct Heard(&'static std::sync::Mutex<String>);

impl log::Log for Heard {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        self.0.lock().unwrap().push_str(&format!("{} {}\n", record.target(), record.args()));
    }

    fn flush(&self) {}
}

#[tokio::test]
async fn neither_the_pin_nor_who_asks_is_logged() {
    static HEARD: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    log::set_boxed_logger(Box::new(Heard(&HEARD))).unwrap();
    log::set_max_level(log::LevelFilter::Debug);

    let app = App::with(|document| (document.pin_enabled, document.pin) = (true, "geheim-4711".to_owned()));
    app.service.songbook().start().await;
    for path in ["/api/library?v=1", "/api/state?client=phone-of-ala", "/api/controls", "/api/audio?id=none"] {
        let and = if path.contains('?') { '&' } else { '?' };
        app.get(&format!("{path}{and}pin=geheim-4711")).await;
        app.get(&format!("{path}{and}pin=geheim-wrong")).await;
    }
    app.service.stop().await;

    let heard = HEARD.lock().unwrap();
    assert!(heard.contains("Songbook listening on port"), "{heard}");
    let ours: Vec<&str> = heard.lines().filter(|line| line.starts_with("uk_")).collect();
    assert!(!ours.iter().any(|line| line.contains("geheim") || line.contains("phone-of-ala")), "{ours:?}");
}

/// Over the whole way: the catalog's tag, the picture, its colour.
#[tokio::test]
async fn a_song_with_a_cover_has_its_tag_in_the_catalog() {
    let app = App::started().await;
    if SidecarLocator::in_folders([]).ffmpeg().is_none() {
        eprintln!("skipped: no ffmpeg");
        return;
    }
    // A picture of 1×1: "toto" has a file that is none, "queen" has no file
    let dot = "P6\n1 1\n255\n".bytes().chain([200, 0, 0]).collect::<Vec<u8>>();
    std::fs::write(app.song_file("abba.jpg"), &dot).unwrap();
    std::fs::write(app.song_file("toto.jpg"), "no picture").unwrap();
    app.service.library_changed();
    let catalog = app.json("/api/library").await;
    let tag = |id: &str| {
        let row = catalog["songs"].as_array().unwrap().iter().find(|song| song[0] == id).unwrap();
        row[10].as_str().map(str::to_owned)
    };
    assert_eq!((None, None), (tag("queen"), tag(USDB)));
    let abba = tag("abba").unwrap();
    assert_eq!(200, app.status_of(&format!("/api/cover?id=abba&v={abba}&w=160")).await);
    assert_eq!(json!({ "color": "#c80000" }), app.json(&format!("/api/cover-color?id=abba&v={abba}")).await);
    for id in ["toto", "queen", "nobody"] {
        assert_eq!(404, app.status_of(&format!("/api/cover?id={id}&w=160")).await, "{id}");
    }
    assert!(app.folder.path().join("covers").is_dir() && app.folder.path().join("previews").is_dir());

    app.host.party(|party| party.marks.blacklisted = ids(&["abba"]));
    app.service.marks_changed();
    assert_eq!(404, app.status_of("/api/cover?id=abba&w=160").await, "not offered");
}
