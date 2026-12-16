//! Not from C#: `UsdbTextDownloader` has no tests there. Time is Tokio's, which jumps ahead when nothing else is left to
//! do, so the real pace is tested without waiting.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep};
use uk_core::songs::UsdbTextsMode;
use uk_store::documents::{Document, UsdbDocument};
use uk_usdb::{DownloadPace, TextsProgress, UsdbService, UsdbTextDownloader, UsdbTextStore};

use crate::fake_client::FakeClient;
use crate::{Data, entry};

struct World {
    _data: Data,
    client: FakeClient,
    texts: Arc<UsdbTextStore>,
    usdb: Arc<UsdbService<FakeClient>>,
    downloader: Arc<UsdbTextDownloader<FakeClient>>,
    reports: Arc<Mutex<Vec<TextsProgress>>>,
    running: JoinHandle<()>,
}

impl World {
    /// Connected, songs 1 to `songs` in the catalog with a text on USDB, and the downloader running.
    async fn start(songs: i32, mode: UsdbTextsMode) -> Self {
        let data = Data::with(&(1..=songs).map(|id| entry(id, 100)).collect::<Vec<_>>());
        UsdbDocument { username: Some("dj".into()), password: Some("pw".into()), full_sync_done: true }
            .save(&data.settings())
            .unwrap();
        let client = FakeClient::default();
        client.usdb().texts = (1..=songs).map(|id| (id, format!("#TITLE:{id}"))).collect();
        let texts = Arc::new(data.texts());
        texts.set_mode(mode).unwrap();
        let usdb = UsdbService::new(client.clone(), data.catalog.clone(), data.settings(), texts.clone(), Box::new(|_| {}));
        let usdb = Arc::new(usdb);
        usdb.internet_changed(true).await;
        client.take_asked();

        let reports: Arc<Mutex<Vec<TextsProgress>>> = Arc::default();
        let on_progress = {
            let reports = reports.clone();
            Box::new(move |progress| reports.lock().unwrap().push(progress))
        };
        let pace = DownloadPace::default();
        let downloader = Arc::new(UsdbTextDownloader::new(usdb.clone(), texts.clone(), data.catalog.clone(), pace, on_progress));
        let running = tokio::spawn({
            let downloader = downloader.clone();
            async move { downloader.run().await }
        });
        Self { _data: data, client, texts, usdb, downloader, reports, running }
    }

    async fn wait_for_texts(&self, count: usize) {
        while self.texts.count() < count {
            assert!(!self.running.is_finished());
            sleep(Duration::from_millis(10)).await;
        }
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.running.abort();
    }
}

fn secs(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds)
}

#[tokio::test(start_paused = true)]
async fn all_texts_are_fetched_one_every_one_and_a_half_seconds() {
    let start = Instant::now();
    let world = World::start(5, UsdbTextsMode::All).await;

    world.wait_for_texts(5).await;

    // Four pauses between five songs.
    let took = start.elapsed();
    assert!(took >= secs(6.0) && took < secs(6.5), "{took:?}");
    sleep(secs(60.0)).await;
    assert_eq!(5, world.client.take_asked().len());
    let progress = world.downloader.progress();
    assert_eq!(TextsProgress { target: 5, done: 5, is_active: false, remaining: Duration::ZERO }, progress);
    assert!(progress.is_complete());
    let reports = world.reports.lock().unwrap().clone();
    assert_eq!(TextsProgress { target: 5, done: 0, is_active: false, remaining: secs(7.5) }, reports[0]);
    assert!(reports.iter().any(|r| r.is_active && r.done == 3 && r.remaining == secs(3.0)), "{reports:?}");
}

#[tokio::test(start_paused = true)]
async fn mode_decides_what_is_fetched() {
    let world = World::start(5, UsdbTextsMode::Loaded).await;
    world.downloader.set_favourites(["usdb::4", "usdb::2", "local::/songs/a.txt", "usdb::x"]);
    sleep(secs(60.0)).await;
    assert_eq!(Vec::<String>::new(), world.client.take_asked());

    world.texts.set_mode(UsdbTextsMode::Favourites).unwrap();
    sleep(secs(60.0)).await;
    let mut asked = world.client.take_asked();
    asked.sort();
    assert_eq!(vec!["text 2", "text 4"], asked);

    // A new favourite, then all: what is there is not fetched again, favourites first.
    world.downloader.set_favourites(["usdb::4", "usdb::2", "usdb::5"]);
    world.texts.set_mode(UsdbTextsMode::All).unwrap();
    sleep(secs(60.0)).await;
    let asked = world.client.take_asked();
    assert_eq!(("text 5", 3), (asked[0].as_str(), asked.len()));
}

#[tokio::test(start_paused = true)]
async fn pause_takes_effect_at_once() {
    let world = World::start(5, UsdbTextsMode::All).await;
    world.wait_for_texts(2).await;

    world.texts.set_paused(true).unwrap();
    sleep(secs(60.0)).await;
    assert_eq!((2, false), (world.texts.count(), world.downloader.progress().is_active));
    // What is missing is still told.
    assert_eq!((5, 2), (world.downloader.progress().target, world.downloader.progress().done));

    world.texts.set_paused(false).unwrap();
    world.wait_for_texts(5).await;
}

#[tokio::test(start_paused = true)]
async fn texts_wait_for_the_internet() {
    let world = World::start(5, UsdbTextsMode::All).await;
    world.wait_for_texts(1).await;
    world.usdb.internet_changed(false).await;
    sleep(secs(60.0)).await;
    let fetched = world.texts.count();
    assert!(fetched < 3);

    world.usdb.internet_changed(true).await;
    world.wait_for_texts(5).await;
}

#[tokio::test(start_paused = true)]
async fn songs_changed_by_a_sync_are_fetched_again() {
    let world = World::start(3, UsdbTextsMode::All).await;
    world.wait_for_texts(3).await;
    sleep(secs(5.0)).await;
    world.client.take_asked();

    world.client.usdb().updated = vec![entry(2, i64::from(i32::MAX))];
    world.usdb.sync(false).await;
    sleep(secs(1.0)).await;

    assert_eq!(vec!["updated 100", "text 2"], world.client.take_asked());
}

#[tokio::test(start_paused = true)]
async fn failure_of_the_network_is_retried_after_a_minute() {
    let world = World::start(2, UsdbTextsMode::All).await;
    world.client.usdb().unreachable = true;
    sleep(secs(50.0)).await;
    let tries = world.client.take_asked().len();
    assert!(tries <= 2, "{tries}");

    world.client.usdb().unreachable = false;
    let start = Instant::now();
    world.wait_for_texts(2).await;
    assert!(start.elapsed() < secs(62.0));
}

#[tokio::test(start_paused = true)]
async fn deleted_song_is_skipped_and_not_asked_again() {
    let world = World::start(3, UsdbTextsMode::All).await;
    world.client.usdb().texts.remove(&2);

    world.wait_for_texts(2).await;
    world.usdb.sync(false).await;
    sleep(secs(10.0)).await;

    let asked = world.client.take_asked();
    assert_eq!(1, asked.iter().filter(|what| *what == "text 2").count(), "{asked:?}");
    let progress = world.downloader.progress();
    assert_eq!((2, 2, true), (progress.target, progress.done, progress.is_complete()));
}

#[tokio::test(start_paused = true)]
async fn many_songs_without_text_in_a_row_mean_a_new_login() {
    let world = World::start(8, UsdbTextsMode::All).await;
    let texts = std::mem::take(&mut world.client.usdb().texts);
    sleep(secs(30.0)).await;
    let asked = world.client.take_asked();
    assert_eq!(
        (5, 1),
        (asked.iter().filter(|what| what.starts_with("text")).count(), asked.iter().filter(|what| *what == "login dj").count()),
        "{asked:?}"
    );

    world.client.usdb().texts = texts;
    world.wait_for_texts(8).await;
}

#[test]
fn percent_is_fine_at_the_start_and_full_only_at_the_end() {
    let percent = |done, target| TextsProgress { target, done, ..TextsProgress::default() }.percent_text();
    let rows = [
        (0, 28_000, "0.0 %"),
        (130, 28_000, "0.4 %"),
        (2799, 28_000, "9.9 %"),
        (12_100, 28_000, "43 %"),
        (27_999, 28_000, "99 %"),
        (5, 5, "100 %"),
        (0, 0, "99 %"),
    ];
    for (done, target, expected) in rows {
        assert_eq!(expected, percent(done, target), "{done} of {target}");
    }
}
