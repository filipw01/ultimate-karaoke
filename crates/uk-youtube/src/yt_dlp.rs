use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use chrono::{NaiveDate, Utc};
use serde::Serialize;
use uk_core::localization::text;
use uk_core::yt_dlp_version::{age_in_days, is_newer};

use crate::lock;
use crate::updater::{YtDlpUpdater, version_of};

const OLD_AFTER_DAYS: i64 = 30;

/// yt-dlp, the program behind every YouTube song: which one runs, whether there is a newer one, and the update. It looks
/// once at start and never updates by itself, so nothing changes in the middle of a party.
pub struct YtDlp {
    updater: YtDlpUpdater,
    state: Mutex<State>,
    on_news: Box<dyn Fn(News) + Send + Sync>,
}

#[derive(Default)]
struct State {
    program: Option<PathBuf>,
    version: Option<String>,
    latest: Option<String>,
    busy: bool,
    note: String,
}

/// For the settings page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YtDlpStatus {
    /// `None`: not found, or it does not start.
    pub version: Option<String>,
    /// `None` until GitHub answered.
    pub latest: Option<String>,
    pub update_available: bool,
    pub is_busy: bool,
    /// "Checking…", "Updating…" or why it failed; empty otherwise.
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// [`YtDlp::status`] is another now.
    Changed,
    /// Found at start. A message for the host: title and detail.
    NewerAvailable {
        title: String,
        detail: String,
    },
    Updated {
        title: String,
        detail: String,
    },
}

impl YtDlp {
    /// `program`: what `SidecarLocator::yt_dlp` found. `on_news` is called on any thread and must not wait for this.
    pub fn new(updater: YtDlpUpdater, program: Option<PathBuf>, on_news: impl Fn(News) + Send + Sync + 'static) -> Self {
        Self { updater, state: Mutex::new(State { program, ..State::default() }), on_news: Box::new(on_news) }
    }

    /// The yt-dlp to run. Ask before every run: after an update it is another one.
    pub fn program(&self) -> Option<PathBuf> {
        lock(&self.state).program.clone()
    }

    pub fn status(&self) -> YtDlpStatus {
        let state = lock(&self.state);
        YtDlpStatus {
            version: state.version.clone(),
            latest: state.latest.clone(),
            update_available: state.update_available(),
            is_busy: state.busy,
            note: state.note.clone(),
        }
    }

    /// Once when the app starts: reads the version, which also makes the first song start sooner on macOS, then looks for
    /// a newer one without a word if that fails. `is_online`: what is known of the connection.
    pub async fn start(&self, is_online: Option<bool>) {
        let Some(program) = self.program() else {
            log::warn!("yt-dlp not found: YouTube songs will not play");
            return;
        };

        let began = Instant::now();
        let version = version_of(&program).await;
        match &version {
            Some(version) => {
                log::info!("yt-dlp {version} (started in {} ms): {}", began.elapsed().as_millis(), program.display());
            }
            None => log::warn!("yt-dlp does not start, YouTube songs will not play: {}", program.display()),
        }
        self.change(|state| state.version = version);

        if is_online == Some(false) || !self.look(true).await {
            return;
        }
        let status = self.status();
        if let (true, Some(latest)) = (status.update_available, status.latest) {
            (self.on_news)(News::NewerAvailable {
                title: text::get("ytdlp.newer_available", "A newer yt-dlp is available"),
                detail: text::format(
                    "ytdlp.newer_available_detail",
                    "{0} — update it in Settings → YouTube. It keeps YouTube songs playing.",
                    &[latest.into()],
                ),
            });
        }
    }

    /// Looks for a newer version. Says whether that worked; does nothing while something else is going on.
    pub async fn check(&self) -> bool {
        self.look(false).await
    }

    async fn look(&self, quietly: bool) -> bool {
        let note = if quietly { String::new() } else { text::get("ytdlp.checking", "Checking…") };
        let Some(_busy) = self.begin(note) else { return false };
        match self.updater.latest_version().await {
            Ok(latest) => {
                let mut state = lock(&self.state);
                log::info!("yt-dlp: newest release {latest}, running {}", state.version.as_deref().unwrap_or("none"));
                state.latest = Some(latest);
                state.note.clear();
                true
            }
            Err(error) => {
                log::info!("yt-dlp: no answer about the newest release: {error}");
                if !quietly {
                    let english = "Could not reach GitHub — are you online?";
                    lock(&self.state).note = text::get("ytdlp.github_unreachable", english);
                }
                false
            }
        }
    }

    /// Installs the newest version; the next YouTube song uses it. Says whether that worked; does nothing while something
    /// else is going on.
    pub async fn update(&self) -> bool {
        let Some(busy) = self.begin(text::get("ytdlp.updating", "Updating… (about 10 seconds)")) else { return false };
        let installed = match self.updater.install_latest().await {
            Ok(installed) => installed,
            Err(error) => {
                log::warn!("yt-dlp was not updated: {error}");
                lock(&self.state).note = text::format("ytdlp.update_failed", "Update failed: {0}", &[error.0.into()]);
                return false;
            }
        };

        let version = installed.version.clone();
        {
            let mut state = lock(&self.state);
            let before = state.version.as_deref().unwrap_or("none");
            log::info!("yt-dlp updated from {before} to {version}: {}", installed.program.display());
            state.program = Some(installed.program);
            state.version = Some(installed.version);
            state.latest.get_or_insert_with(|| version.clone());
            state.note.clear();
        }
        drop(busy);
        (self.on_news)(News::Updated {
            title: text::get("ytdlp.updated", "yt-dlp updated"),
            detail: text::format("ytdlp.updated_detail", "Version {0} — used from the next YouTube song on.", &[version.into()]),
        });
        true
    }

    /// For a failure that a newer yt-dlp would likely end: nobody at a party can know that YouTube changed something.
    pub fn hint(&self) -> String {
        self.hint_on(Utc::now().date_naive())
    }

    /// As [`YtDlp::hint`], with the date given.
    pub fn hint_on(&self, today: NaiveDate) -> String {
        let state = lock(&self.state);
        if let (true, Some(latest)) = (state.update_available(), &state.latest) {
            let english = "A newer yt-dlp is available ({0}) — update it in Settings → YouTube.";
            return text::format("ytdlp.hint_newer", english, &[latest.as_str().into()]);
        }
        match state.version.as_deref().and_then(|version| age_in_days(version, today)) {
            Some(days) if days > OLD_AFTER_DAYS => {
                let english = "Your yt-dlp is {0} days old — check for an update in Settings → YouTube.";
                text::format("ytdlp.hint_old", english, &[(days as i32).into()])
            }
            _ => text::get("ytdlp.hint_check", "If this keeps happening, check for a yt-dlp update in Settings → YouTube."),
        }
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut lock(&self.state));
        (self.on_news)(News::Changed);
    }

    fn begin(&self, note: String) -> Option<Busy<'_>> {
        {
            let mut state = lock(&self.state);
            if state.busy {
                return None;
            }
            state.busy = true;
            state.note = note;
        }
        (self.on_news)(News::Changed);
        Some(Busy(self))
    }
}

impl State {
    fn update_available(&self) -> bool {
        matches!((&self.latest, &self.version), (Some(latest), Some(version)) if is_newer(latest, version))
    }
}

/// Ends the work also when its future is dropped halfway.
struct Busy<'a>(&'a YtDlp);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.change(|state| state.busy = false);
    }
}
