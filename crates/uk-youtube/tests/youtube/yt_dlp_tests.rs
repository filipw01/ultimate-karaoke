use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::NaiveDate;
use uk_youtube::{News, YtDlp};

use crate::updater_tests::GitHub;

type Heard = Arc<Mutex<Vec<News>>>;

fn yt_dlp(github: &GitHub, program: Option<PathBuf>) -> (YtDlp, Heard) {
    let heard = Heard::default();
    let hears = heard.clone();
    (YtDlp::new(github.updater(), program, move |news| hears.lock().unwrap().push(news)), heard)
}

/// With `installed` in place, `newest` at GitHub.
async fn party(installed: &str, newest: &str) -> (GitHub, YtDlp, Heard) {
    let github = GitHub::with(installed).await;
    let program = github.updater().install_latest().await.unwrap().program;
    github.publish(newest);
    let (yt_dlp, heard) = yt_dlp(&github, Some(program));
    (github, yt_dlp, heard)
}

/// All but [`News::Changed`].
fn messages(heard: &Heard) -> Vec<News> {
    heard.lock().unwrap().iter().filter(|news| **news != News::Changed).cloned().collect()
}

#[tokio::test]
async fn at_start_it_says_that_there_is_a_newer_one_and_changes_nothing() {
    let (_github, yt_dlp, heard) = party("2026.10.21", "2026.12.06").await;

    yt_dlp.start(None).await;

    let status = yt_dlp.status();
    assert_eq!((Some("2026.10.21"), Some("2026.12.06")), (status.version.as_deref(), status.latest.as_deref()));
    assert!(status.update_available && !status.is_busy);
    assert_eq!("", status.note);
    let detail = "2026.12.06 — update it in Settings → YouTube. It keeps YouTube songs playing.".into();
    assert_eq!([News::NewerAvailable { title: "A newer yt-dlp is available".into(), detail }], messages(&heard)[..]);
}

#[tokio::test]
async fn at_start_it_is_silent_when_current_offline_or_missing() {
    let (github, yt_dlp, heard) = party("2026.12.06", "2026.12.06").await;
    yt_dlp.start(Some(true)).await;
    assert!(!yt_dlp.status().update_available);
    assert_eq!(0, messages(&heard).len());

    let asked = github.server.requests().len();
    yt_dlp.start(Some(false)).await;
    assert_eq!(asked, github.server.requests().len());

    github.server.remove("/latest");
    yt_dlp.start(None).await;
    assert_eq!(("", false), (&*yt_dlp.status().note, yt_dlp.status().is_busy));

    let (none, heard) = self::yt_dlp(&github, None);
    none.start(None).await;
    assert_eq!((None, None), (none.program(), none.status().version));
    assert_eq!(0, heard.lock().unwrap().len());
}

#[tokio::test]
async fn an_update_is_what_runs_next() {
    let github = GitHub::with("2026.12.06").await;
    // The one that came with the app.
    let own = GitHub::with("2026.10.21").await;
    let (yt_dlp, heard) = yt_dlp(&github, Some(own.updater().install_latest().await.unwrap().program));
    yt_dlp.start(Some(true)).await;
    assert_eq!(Some(own.program()), yt_dlp.program());

    assert!(yt_dlp.update().await);

    assert_eq!(Some(github.program()), yt_dlp.program());
    let status = yt_dlp.status();
    assert_eq!((Some("2026.12.06"), false, false), (status.version.as_deref(), status.update_available, status.is_busy));
    let detail = "Version 2026.12.06 — used from the next YouTube song on.".into();
    assert_eq!(Some(&News::Updated { title: "yt-dlp updated".into(), detail }), messages(&heard).last());
}

#[tokio::test]
async fn an_update_also_helps_when_there_was_none() {
    let github = GitHub::with("2026.12.06").await;
    let (yt_dlp, _) = yt_dlp(&github, None);

    assert!(yt_dlp.update().await);

    assert_eq!(Some(github.program()), yt_dlp.program());
    assert_eq!(Some("2026.12.06".into()), yt_dlp.status().latest);
}

#[tokio::test]
async fn failures_are_said_where_the_host_asked() {
    let (github, yt_dlp, heard) = party("2026.10.21", "2026.12.06").await;
    yt_dlp.start(Some(false)).await;

    github.server.remove("/latest");
    assert!(!yt_dlp.check().await);
    assert_eq!("Could not reach GitHub — are you online?", yt_dlp.status().note);
    assert_eq!(None, yt_dlp.status().latest);

    github.publish_file("<html>");
    assert!(!yt_dlp.update().await);
    assert!(yt_dlp.status().note.starts_with("Update failed: "), "{}", yt_dlp.status().note);
    assert!(!yt_dlp.status().is_busy);
    assert_eq!(Some(github.program()), yt_dlp.program());
    assert_eq!(0, messages(&heard).len());

    github.publish("2026.12.06");
    assert!(yt_dlp.check().await);
    assert_eq!("", yt_dlp.status().note);
}

#[tokio::test]
async fn only_one_thing_at_a_time() {
    let (github, yt_dlp, _) = party("2026.10.21", "2026.12.06").await;
    let asked = github.server.requests().len();

    let done = tokio::join!(yt_dlp.update(), yt_dlp.update(), yt_dlp.check());

    assert_eq!((true, false, false), done);
    assert_eq!(asked + 1, github.server.requests().len());
}

#[tokio::test]
async fn an_update_given_up_halfway_does_not_block_the_next() {
    let (_github, yt_dlp, _) = party("2026.10.21", "2026.12.06").await;
    {
        let update = yt_dlp.update();
        tokio::pin!(update);
        // Polled once, then dropped.
        let first = std::future::poll_fn(|context| std::task::Poll::Ready(update.as_mut().poll(context).is_ready()));
        assert!(!first.await);
        assert!(yt_dlp.status().is_busy);
    }

    assert!(!yt_dlp.status().is_busy);
    assert!(yt_dlp.update().await);
}

#[tokio::test]
async fn the_hint_names_the_newer_version_or_the_age() {
    let (_github, yt_dlp, _) = party("2026.10.21", "2026.12.06").await;
    let on = |month, day| yt_dlp.hint_on(NaiveDate::from_ymd_opt(2026, month, day).unwrap());
    let check = "If this keeps happening, check for a yt-dlp update in Settings → YouTube.";
    assert_eq!(check, on(12, 17));

    yt_dlp.start(Some(false)).await;
    assert_eq!(check, on(11, 20));
    assert_eq!("Your yt-dlp is 31 days old — check for an update in Settings → YouTube.", on(11, 21));

    assert!(yt_dlp.check().await);
    assert_eq!("A newer yt-dlp is available (2026.12.06) — update it in Settings → YouTube.", on(11, 20));
}
