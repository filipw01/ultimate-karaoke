use uk_store::JsonSettingsStore;
use uk_store::documents::{Document, SongbookDocument};

use crate::app::App;

#[tokio::test]
async fn it_starts_with_the_app_if_the_dj_wants_that() {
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

#[cfg(unix)]
#[tokio::test]
async fn the_dj_hears_of_a_lost_link() {
    use std::time::Duration;
    use uk_app::songbook::SongbookNews;

    let app = App::with(|document| document.public_link = true);
    let program = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/songbook/programs/cloudflared.sh");
    std::os::unix::fs::symlink(program, app.folder.path().join("cloudflared")).unwrap();
    app.service.songbook().set_link_retry_delay(Duration::from_millis(10));
    app.service.songbook().start().await;

    for _ in 0..1000 {
        if let [SongbookNews::LinkLost(message)] = &app.messages()[..] {
            assert_eq!("Public songbook link lost", message.title);
            app.service.stop().await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("waited in vain, status: {:?}", app.service.songbook().status());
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
    for path in ["/api/library?v=1", "/api/state?client=phone-of-ala", "/api/dj/state", "/api/audio?id=none"] {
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
