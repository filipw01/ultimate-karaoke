use std::path::PathBuf;
use std::time::{Duration, Instant};

use uk_youtube::{Shown, YouTubeErrors, YtDlp, YtDlpUpdater};

fn yt_dlp() -> YtDlp {
    let nowhere = "http://127.0.0.1:9";
    YtDlp::new(YtDlpUpdater::at(PathBuf::from("unused"), nowhere, nowhere).unwrap(), None, |_| {})
}

fn dialog(title: &str, reasons: &[&str]) -> Shown {
    Shown::Dialog { title: title.into(), reasons: reasons.iter().map(|&reason| reason.into()).collect() }
}

#[test]
fn a_failure_is_a_dialog_with_the_hint_only_where_an_update_may_help() {
    let (errors, yt_dlp, now) = (YouTubeErrors::default(), yt_dlp(), Instant::now());
    let show = |may_help| errors.show("Cannot load", vec!["Why.".into()], may_help, false, &yt_dlp, now);

    assert_eq!(dialog("Cannot load", &["Why."]), show(false));
    let hint = "If this keeps happening, check for a yt-dlp update in Settings → YouTube.";
    assert_eq!(dialog("Cannot load", &["Why.", hint]), show(true));
}

#[test]
fn youtubes_pause_is_explained_once_in_half_an_hour() {
    let (errors, yt_dlp, start) = (YouTubeErrors::default(), yt_dlp(), Instant::now());
    let after = |minutes: u64, paused| {
        errors.show("Cannot load", vec!["Why.".into()], false, paused, &yt_dlp, start + Duration::from_secs(60 * minutes))
    };
    let explained = dialog("YouTube is paused for a while", &["Why."]);

    assert_eq!(explained, after(0, true));
    assert!(matches!(after(1, true), Shown::Toast { title, .. } if title == "YouTube is still paused"));
    assert!(matches!(after(29, true), Shown::Toast { .. }));
    assert_eq!(dialog("Cannot load", &["Why."]), after(29, false));
    // Counted from the dialog, not from the last toast.
    assert_eq!(explained, after(30, true));
}
