//! What keeps YouTube songs playing: yt-dlp with its card in the settings, YouTube's pictures, and what the host is told when
//! a song fails.

use std::path::PathBuf;
use std::time::Instant;

use chrono::Local;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;
use uk_app::playback::Problem;
use uk_app::{Said, SaidArg};
use uk_store::{AppPaths, SidecarLocator};
use uk_youtube::{News, Shown, Thumbnails, YouTubeErrors, YtDlp, YtDlpUpdater};

use crate::desktop::{Notice, NoticeKind, send};

pub struct YouTube {
    yt_dlp: YtDlp,
    js_runtime: Option<PathBuf>,
    errors: YouTubeErrors,
    /// None: a check, which asks nobody.
    thumbnails: Option<Thumbnails>,
}

/// yt-dlp, for the settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct YtDlpState {
    /// null: not found, or it does not start.
    pub version: Option<String>,
    /// null until GitHub answered.
    pub latest: Option<String>,
    pub update_available: bool,
    pub is_busy: bool,
    /// What it does now or why it failed, as a sentence; empty otherwise.
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct YtDlpChanged(pub YtDlpState);

/// A song did not load or broke off. The page shows it until the host closes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
pub struct SongFailed {
    pub title: String,
    /// Plain sentences.
    pub reasons: Vec<String>,
    /// What a host copies into a report.
    pub details: Option<String>,
}

impl YouTube {
    fn state(&self) -> YtDlpState {
        let status = self.yt_dlp.status();
        YtDlpState {
            version: status.version,
            latest: status.latest,
            update_available: status.update_available,
            is_busy: status.is_busy,
            note: status.note,
        }
    }

    /// For every lookup: after an update it is another program.
    pub fn programs(&self) -> uk_media::youtube::YtDlp {
        let js_runtime = self.js_runtime.clone();
        uk_media::youtube::YtDlp {
            path: self.yt_dlp.program(),
            js_runtime: js_runtime.map(|path| uk_media::youtube::JsRuntime { name: "quickjs".into(), path }),
        }
    }

    /// The video's picture on this computer. Waits for YouTube the first time.
    pub fn thumbnail(&self, video_id: &str) -> Option<PathBuf> {
        let thumbnails = self.thumbnails.as_ref()?;
        tauri::async_runtime::block_on(thumbnails.get(video_id))
    }
}

/// Before anything plays. `quiet`: a check, which asks neither GitHub nor YouTube by itself.
pub fn start(app: &AppHandle, paths: &AppPaths, quiet: bool) -> Result<(), Box<dyn std::error::Error>> {
    let programs = SidecarLocator::new(paths);
    let updater = YtDlpUpdater::new(paths.sidecars()).map_err(|e| e.0)?;
    let on_news = {
        let app = app.clone();
        move |news| tell(&app, news)
    };
    app.manage(YouTube {
        yt_dlp: YtDlp::new(updater, programs.yt_dlp(), on_news),
        js_runtime: programs.js_runtime(),
        errors: YouTubeErrors::default(),
        thumbnails: if quiet { None } else { Some(Thumbnails::new(paths.cache.join("thumbs"))?) },
    });
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        app.state::<YouTube>().yt_dlp.start(quiet.then_some(false)).await;
    });
    Ok(())
}

fn tell(app: &AppHandle, news: News) {
    // Made of these keys in uk-youtube: so they follow a change of language
    let status = app.state::<YouTube>().yt_dlp.status();
    let version = |v: Option<String>| vec![SaidArg::Text(v.unwrap_or_default())];
    let (kind, title, detail) = match news {
        News::Changed => return send(app, YtDlpChanged(app.state::<YouTube>().state())),
        News::NewerAvailable { title, detail } => (
            NoticeKind::Warning,
            Said::keyed(title, "ytdlp.newer_available", vec![]),
            Said::keyed(detail, "ytdlp.newer_available_detail", version(status.latest)),
        ),
        News::Updated { title, detail } => (
            NoticeKind::Success,
            Said::keyed(title, "ytdlp.updated", vec![]),
            Said::keyed(detail, "ytdlp.updated_detail", version(status.version)),
        ),
    };
    send(app, Notice { kind, title, detail, during_song: false });
}

/// Tells the host why a song failed: in a window, or, while YouTube's pause goes on, in a short message.
pub fn tell_failure(app: &AppHandle, title: &str, problem: &Problem) {
    let youtube = app.state::<YouTube>();
    let Problem { reasons, details, yt_dlp_may_help, youtube_paused, .. } = problem;
    let reasons = reasons.iter().map(|reason| reason.text.clone()).collect();
    let shown = youtube.errors.show(title, reasons, *yt_dlp_may_help, *youtube_paused, &youtube.yt_dlp, Instant::now());
    match shown {
        Shown::Dialog { title, reasons } => {
            let version = youtube.yt_dlp.status().version;
            let details = details.as_deref().map(|details| report(details, version.as_deref()));
            send(app, SongFailed { title, reasons, details });
        }
        Shown::Toast { title, detail } => {
            let (title, detail) =
                (Said::keyed(title, "youtube.paused_toast", vec![]), Said::keyed(detail, "youtube.paused_toast_detail", vec![]));
            send(app, Notice { kind: NoticeKind::Warning, title, detail, during_song: false });
        }
    }
}

/// Versions, system and time, then the player's own words.
fn report(details: &str, yt_dlp: Option<&str>) -> String {
    let (os, processor) = (std::env::consts::OS, std::env::consts::ARCH);
    let (app, yt_dlp) = (env!("CARGO_PKG_VERSION"), yt_dlp.unwrap_or("?"));
    let time = Local::now().format("%Y-%m-%d %H:%M:%S");
    format!("Ultimate Karaoke {app} · {os} ({processor})\nyt-dlp {yt_dlp}\nTime: {time}\n{details}")
}

#[tauri::command]
pub fn yt_dlp(youtube: State<YouTube>) -> YtDlpState {
    youtube.state()
}

/// Looks for a newer version; with one known, installs it. How it goes is in [`YtDlpChanged`].
#[tauri::command]
pub async fn update_yt_dlp(app: AppHandle) {
    let youtube = app.state::<YouTube>();
    if youtube.yt_dlp.status().update_available {
        youtube.yt_dlp.update().await;
    } else {
        youtube.yt_dlp.check().await;
    }
}

#[cfg(test)]
mod tests {
    use super::report;

    #[test]
    fn a_report_starts_with_the_versions() {
        let report = report("Media: youtube:abc\n\nERROR: no", None);
        let lines: Vec<&str> = report.lines().collect();
        assert!(lines[0].starts_with("Ultimate Karaoke "));
        assert_eq!(lines[1], "yt-dlp ?");
        assert!(lines[2].starts_with("Time: 20"));
        assert_eq!(lines[3..], ["Media: youtube:abc", "", "ERROR: no"]);
    }
}
