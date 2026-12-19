//! USDB as the app uses it: whether the internet is there, the account and the sync (`uk-usdb`), and what the page sees of
//! them. Tests and checks have a site of their own: nothing but a normal start asks the real one.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, async_runtime};
use tauri_specta::Event;
use uk_core::localization::text;
use uk_core::songs::{UsdbCatalog, UsdbCatalogEntry};
use uk_http::reqwest::Client;
use uk_store::{JsonSettingsStore, Library};
use uk_usdb::{DownloadPace, HttpUsdbClient, TextsProgress, UsdbEvent, UsdbService, UsdbTextDownloader, UsdbTextStore};

use crate::desktop::{Desktop, Notice, NoticeKind, lock, send};
use crate::mirrors::TextsMode;

/// Where the songs come from.
#[derive(Debug, Clone, PartialEq)]
pub enum Site {
    Usdb,
    /// `--usdb-url`: a server that answers like USDB. Whether it can be reached decides about "offline" too.
    At(String),
    /// A check without such a server: always offline.
    Nowhere,
}

/// Nobody listens there.
const NOWHERE: &str = "http://127.0.0.1:9";

// Ultrastar DJ's: an endpoint without content on the very host the app needs, and its times.
const PROBE: &str = "https://www.youtube.com/generate_204";
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const ONLINE_EVERY: Duration = Duration::from_secs(15);
/// Back as soon as the connection is.
const OFFLINE_EVERY: Duration = Duration::from_secs(3);
/// So often a failed probe is repeated before it counts: a router that blinks is nobody's concern.
const CONFIRM: usize = 2;
const CONFIRM_AFTER: Duration = Duration::from_secs(2);

/// [`UsdbState`] is another one.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct UsdbChanged;

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UsdbState {
    /// Its songs are in the library.
    pub enabled: bool,
    /// Its songs can be loaded.
    pub online: bool,
    pub connected: bool,
    pub syncing: bool,
    /// A login is stored.
    pub has_login: bool,
    pub username: Option<String>,
    /// What the account is doing, as a sentence.
    pub status: String,
    /// In the catalog, also while it is switched off.
    pub songs: u32,
    pub texts: TextsState,
}

/// The song texts kept on this computer.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TextsState {
    pub mode: TextsMode,
    pub paused: bool,
    pub folder: String,
    pub is_own_folder: bool,
    pub on_disk: u32,
    /// How many the mode wants; 0: none beyond the loaded ones.
    pub target: u32,
    pub done: u32,
    pub percent: String,
    pub active: bool,
    pub complete: bool,
    pub minutes_left: f64,
}

pub struct Usdb {
    service: Arc<UsdbService<HttpUsdbClient>>,
    pub texts: Arc<UsdbTextStore>,
    downloader: UsdbTextDownloader<HttpUsdbClient>,
    site: Site,
    /// None until it was asked.
    internet: Mutex<Option<bool>>,
}

impl Usdb {
    pub fn open(
        app: &AppHandle,
        site: Site,
        settings: JsonSettingsStore,
        catalog: Arc<dyn UsdbCatalog>,
        own_folder: PathBuf,
    ) -> Result<Self, String> {
        let client = match &site {
            Site::Usdb => HttpUsdbClient::new(),
            Site::At(url) => HttpUsdbClient::at(url),
            Site::Nowhere => HttpUsdbClient::at(NOWHERE),
        };
        let texts = Arc::new(UsdbTextStore::new(settings.clone(), own_folder, catalog.clone()));
        let on_event = {
            let app = app.clone();
            move |event| on_usdb_event(&app, event)
        };
        let client = client.map_err(|e| e.to_string())?;
        let service = Arc::new(UsdbService::new(client, catalog.clone(), settings, texts.clone(), Box::new(on_event)));
        let on_progress = {
            let app = app.clone();
            move |_: TextsProgress| send(&app, UsdbChanged)
        };
        let downloader =
            UsdbTextDownloader::new(service.clone(), texts.clone(), catalog, DownloadPace::default(), Box::new(on_progress));
        Ok(Self { service, texts, downloader, site, internet: Mutex::default() })
    }

    /// From here on it watches the internet, connects with the stored login and downloads the texts the host wants.
    pub fn start(self: &Arc<Self>, app: &AppHandle) {
        let this = self.clone();
        async_runtime::spawn(async move { this.downloader.run().await });
        let (this, app) = (self.clone(), app.clone());
        async_runtime::spawn(async move {
            let probe = Probe::new(&this.site);
            loop {
                let before = *lock(&this.internet);
                let online = is_online(before, CONFIRM_AFTER, || probe.ask()).await;
                if before != Some(online) {
                    this.internet_is(&app, before, online);
                }
                tokio::time::sleep(if online { ONLINE_EVERY } else { OFFLINE_EVERY }).await;
            }
        });
    }

    fn internet_is(self: &Arc<Self>, app: &AppHandle, before: Option<bool>, online: bool) {
        *lock(&self.internet) = Some(online);
        log::info!("Internet: {}", if online { "there" } else { "not there" });
        // In a check without a site there is nothing to tell
        if self.site != Site::Nowhere
            && let Some(notice) = notice_of(before, online)
        {
            send(app, notice);
        }
        // A login and a sync follow: the next look at the internet does not wait for them
        let this = self.clone();
        async_runtime::spawn(async move { this.service.internet_changed(online).await });
    }

    pub fn is_offline(&self) -> bool {
        *lock(&self.internet) == Some(false)
    }

    /// From disk, else from the site. Blocks.
    pub fn song_text(&self, usdb_id: i32, mtime: Option<i64>) -> Result<String, String> {
        async_runtime::block_on(self.service.song_txt(usdb_id, mtime)).map_err(|e| e.message)
    }

    pub fn set_favourites<'a>(&self, song_ids: impl IntoIterator<Item = &'a str>) {
        self.downloader.set_favourites(song_ids);
    }

    /// Returns when the first sync is over. False: wrong login. The status tells the rest, also what failed.
    pub async fn connect(&self, username: &str, password: &str) -> bool {
        self.service.connect(username.trim(), password).await.unwrap_or(false)
    }

    pub async fn disconnect(&self) {
        self.service.disconnect().await;
    }

    pub async fn sync(&self, full: bool) {
        self.service.sync(full).await;
    }

    pub fn stop_sync(&self) {
        self.service.abort_sync();
    }

    /// Looks at the folder of the texts: not for the window's thread.
    pub fn state(&self, library: &Library) -> UsdbState {
        let progress = self.downloader.progress();
        UsdbState {
            enabled: library.usdb_enabled(),
            online: library.is_available(UsdbCatalogEntry::SOURCE_ID),
            connected: self.service.is_connected(),
            syncing: self.service.is_syncing(),
            has_login: self.service.has_credentials(),
            username: self.service.username(),
            status: self.service.status().to_string(),
            songs: self.service.catalog_count() as u32,
            texts: TextsState {
                mode: self.texts.mode().into(),
                paused: self.texts.is_paused(),
                folder: self.texts.folder().display().to_string(),
                is_own_folder: self.texts.is_default_folder(),
                on_disk: self.texts.count() as u32,
                target: progress.target as u32,
                done: progress.done as u32,
                percent: progress.percent_text(),
                active: progress.is_active,
                complete: progress.is_complete(),
                minutes_left: progress.remaining.as_secs_f64() / 60.0,
            },
        }
    }
}

fn on_usdb_event(app: &AppHandle, event: UsdbEvent) {
    let Some(desktop) = app.try_state::<Desktop>() else { return };
    match event {
        UsdbEvent::Changed => {}
        UsdbEvent::Online(online) => desktop.library.set_usdb_online(online),
        UsdbEvent::CatalogChanged => {
            if let Err(e) = desktop.library.refresh_usdb() {
                log::warn!("The USDB songs could not be read: {e}");
            }
        }
        UsdbEvent::Unreachable { error } => send(
            app,
            Notice {
                kind: NoticeKind::Warning,
                during_song: false,
                title: text::get("usdb.offline_toast", "USDB is offline"),
                detail: text::get("usdb.offline_toast_detail", "USDB songs are greyed out until it connects. ") + &error,
            },
        ),
    }
    send(app, UsdbChanged);
}

// --- The internet ---

struct Probe {
    http: Client,
    url: Option<String>,
}

impl Probe {
    fn new(site: &Site) -> Self {
        let http = uk_http::client().timeout(PROBE_TIMEOUT).build().unwrap_or_default();
        let url = match site {
            Site::Usdb => Some(PROBE.into()),
            Site::At(url) => Some(url.clone()),
            Site::Nowhere => None,
        };
        Self { http, url }
    }

    /// Any answer will do.
    async fn ask(&self) -> bool {
        match &self.url {
            Some(url) => self.http.head(url).send().await.is_ok(),
            None => false,
        }
    }
}

/// `before`: what it was. Only two more failures in a row make "offline" of "online" or "not known yet".
async fn is_online<F: Future<Output = bool>>(before: Option<bool>, confirm_after: Duration, ask: impl Fn() -> F) -> bool {
    let mut online = ask().await;
    for _ in 0..CONFIRM {
        if online || before == Some(false) {
            break;
        }
        tokio::time::sleep(confirm_after).await;
        online = ask().await;
    }
    online
}

/// Being online at the start is no news.
fn notice_of(before: Option<bool>, online: bool) -> Option<Notice> {
    match (before, online) {
        (Some(false), true) => Some(Notice {
            kind: NoticeKind::Success,
            during_song: false,
            title: text::get("net.back_online", "Back online"),
            detail: text::get("net.back_online_detail", "YouTube and USDB songs can play again."),
        }),
        (_, false) => Some(Notice {
            kind: NoticeKind::Warning,
            during_song: false,
            title: text::get("net.offline", "You're offline"),
            detail: {
                let english = "YouTube and USDB songs can't play until the connection is back. Local songs work.";
                text::get("net.offline_detail", english)
            },
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    async fn asked(before: Option<bool>, answers: &[bool]) -> (bool, usize) {
        let left = RefCell::new(answers.to_vec());
        let ask = || {
            let answer = left.borrow_mut().remove(0);
            async move { answer }
        };
        let online = is_online(before, Duration::ZERO, ask).await;
        (online, answers.len() - left.into_inner().len())
    }

    #[tokio::test]
    async fn a_blink_of_the_router_is_not_offline() {
        assert_eq!(asked(Some(true), &[true, false]).await, (true, 1));
        assert_eq!(asked(Some(true), &[false, true, false]).await, (true, 2));
        assert_eq!(asked(Some(true), &[false, false, false]).await, (false, 3));
        assert_eq!(asked(None, &[false, false, false]).await, (false, 3));
        // Known to be offline: one question each time
        assert_eq!(asked(Some(false), &[false, true]).await, (false, 1));
        assert_eq!(asked(Some(false), &[true]).await, (true, 1));
    }

    #[test]
    fn only_news_is_told() {
        assert!(notice_of(None, true).is_none() && notice_of(Some(true), true).is_none());
        assert_eq!(notice_of(None, false).unwrap().kind, NoticeKind::Warning);
        assert_eq!(notice_of(Some(false), true).unwrap().kind, NoticeKind::Success);
    }
}
