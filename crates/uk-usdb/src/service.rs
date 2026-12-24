use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio_util::sync::CancellationToken;
use uk_core::songs::{UsdbCatalog, UsdbClient, UsdbError};
use uk_store::JsonSettingsStore;
use uk_store::documents::{Document, UsdbDocument};

use crate::client::{login_rejected, not_connected};
use crate::{UsdbStatus, UsdbTextStore};

/// Called on whichever thread changed something, never while the service is locked.
pub type OnUsdbEvent = Box<dyn Fn(UsdbEvent) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsdbEvent {
    /// [`UsdbService::status`] or anything else it tells is another one.
    Changed,
    /// USDB songs can be loaded or not: `Library::set_usdb_online`.
    Online(bool),
    /// `Library::refresh_usdb`.
    CatalogChanged,
    /// Tell the host: the internet works but USDB does not, so its songs are greyed.
    Unreachable { error: String },
}

/// The USDB account, the sync of the song list, and song texts on demand. The login is stored, so the app connects again
/// when it starts; texts are kept on disk, so a song that was loaded once plays without USDB.
pub struct UsdbService<C> {
    client: C,
    catalog: Arc<dyn UsdbCatalog>,
    settings: JsonSettingsStore,
    texts: Arc<UsdbTextStore>,
    on_event: OnUsdbEvent,
    state: Mutex<State>,
    logging_in: tokio::sync::Mutex<()>,
    /// Held during a sync.
    syncing: tokio::sync::Mutex<()>,
}

struct State {
    document: UsdbDocument,
    status: UsdbStatus,
    /// `None` until the first check.
    internet: Option<bool>,
    /// Set during a sync.
    stop_sync: Option<CancellationToken>,
}

impl<C: UsdbClient> UsdbService<C> {
    pub fn new(
        client: C,
        catalog: Arc<dyn UsdbCatalog>,
        settings: JsonSettingsStore,
        texts: Arc<UsdbTextStore>,
        on_event: OnUsdbEvent,
    ) -> Self {
        let document = UsdbDocument::load(&settings);
        let state = State { document, status: UsdbStatus::Idle, internet: None, stop_sync: None };
        Self {
            client,
            catalog,
            settings,
            texts,
            on_event,
            state: Mutex::new(state),
            logging_in: tokio::sync::Mutex::default(),
            syncing: tokio::sync::Mutex::default(),
        }
    }

    pub fn username(&self) -> Option<String> {
        self.state().document.username.clone()
    }

    pub fn has_credentials(&self) -> bool {
        self.credentials().is_some()
    }

    pub fn is_connected(&self) -> bool {
        self.client.is_logged_in()
    }

    pub fn is_syncing(&self) -> bool {
        self.state().stop_sync.is_some()
    }

    pub fn status(&self) -> UsdbStatus {
        self.state().status.clone()
    }

    /// Songs in the catalog.
    pub fn catalog_count(&self) -> usize {
        self.catalog.count().unwrap_or_default()
    }

    pub(crate) fn is_internet_missing(&self) -> bool {
        self.state().internet == Some(false)
    }

    /// The internet came or went. Offline: USDB songs greyed. Back: usable again if the session still holds, else a new
    /// login and a sync.
    pub async fn internet_changed(&self, online: bool) {
        self.state().internet = Some(online);
        let Some((username, _)) = self.credentials() else { return };
        if !online {
            self.tell(UsdbEvent::Online(false));
            self.set_status(UsdbStatus::NoInternet);
        } else if self.is_connected() {
            self.tell(UsdbEvent::Online(true));
            self.set_status(UsdbStatus::Connected { username });
        } else {
            self.auto_connect().await;
        }
    }

    /// At the start of the app, after the first [`internet_changed`](Self::internet_changed): connects with the stored
    /// login, if there is one, and fetches what changed.
    pub async fn auto_connect(&self) {
        let Some((username, password)) = self.credentials() else { return };
        if self.is_internet_missing() {
            self.tell(UsdbEvent::Online(false));
            self.set_status(UsdbStatus::NoInternet);
            return;
        }

        if let Err(e) = self.connect(&username, &password).await {
            log::warn!("USDB auto-connect failed: {e}");
            let internet = self.state().internet;
            if internet == Some(true) {
                self.tell(UsdbEvent::Unreachable { error: e.message.text });
            }
        }
    }

    /// Logs in, stores the login and syncs: everything the first time, then the changes. `false`: USDB refused the login.
    /// An error: USDB could not be asked.
    pub async fn connect(&self, username: &str, password: &str) -> Result<bool, UsdbError> {
        self.set_status(UsdbStatus::Connecting);
        let accepted = {
            let _logging_in = self.logging_in.lock().await;
            self.client.login(username, password).await
        };
        match accepted {
            Ok(true) => {}
            Ok(false) => {
                self.set_status(UsdbStatus::LoginRejected);
                return Ok(false);
            }
            Err(e) => {
                self.set_status(UsdbStatus::Offline { error: e.message.text.clone() });
                return Err(e);
            }
        }

        self.change_document(|document| {
            document.username = Some(username.to_owned());
            document.password = Some(password.to_owned());
        });
        self.tell(UsdbEvent::Online(true));
        self.set_status(UsdbStatus::Connected { username: username.to_owned() });
        let full = !self.state().document.full_sync_done;
        self.sync(full).await;
        Ok(true)
    }

    /// Full: every page, kept as it arrives. Otherwise the changes since the newest song in the catalog. Does nothing
    /// while another sync runs or without a login; [`status`](Self::status) tells how it went.
    pub async fn sync(&self, full: bool) {
        let Ok(_syncing) = self.syncing.try_lock() else { return };
        if !self.is_connected() {
            return;
        }

        let stop = CancellationToken::new();
        // Also when this future is dropped.
        let _finished = scope_end(|| self.state().stop_sync = None);
        self.state().stop_sync = Some(stop.clone());
        self.set_status(if full { UsdbStatus::Downloading { songs: 0 } } else { UsdbStatus::CheckingChanges });
        let result = tokio::select! {
            biased;
            () = stop.cancelled() => None,
            result = async { if full { self.fetch_all().await.map(|()| None) } else { self.fetch_changes().await.map(Some) } } => {
                Some(result)
            }
        };
        let songs = self.catalog_count();
        let status = match result {
            Some(Ok(updated)) => UsdbStatus::Synced { songs, updated },
            None => UsdbStatus::Stopped { songs, full },
            Some(Err(e)) => {
                log::warn!("USDB sync failed: {e}");
                UsdbStatus::SyncFailed { error: e.message.text }
            }
        };
        self.state().stop_sync = None;
        self.texts.refresh_names();
        self.tell(UsdbEvent::CatalogChanged);
        self.set_status(status);
    }

    async fn fetch_all(&self) -> Result<(), UsdbError> {
        let mut songs = 0;
        self.client
            .fetch_all_pages(|page| {
                self.catalog.upsert(&page).map_err(catalog_failed)?;
                songs += page.len();
                self.set_status(UsdbStatus::Downloading { songs });
                Ok(())
            })
            .await?;
        self.change_document(|document| document.full_sync_done = true);
        Ok(())
    }

    async fn fetch_changes(&self) -> Result<usize, UsdbError> {
        let watermark = self.catalog.watermark().map_err(catalog_failed)?;
        let updated = self.client.fetch_updated(&watermark, |_| {}).await?;
        self.catalog.upsert(&updated).map_err(catalog_failed)?;
        Ok(updated.len())
    }

    /// Keeps what was fetched.
    pub fn abort_sync(&self) {
        if let Some(stop) = &self.state().stop_sync {
            stop.cancel();
        }
    }

    /// Forgets the account and removes the USDB songs from the library. Song texts on disk stay.
    pub async fn disconnect(&self) {
        self.abort_sync();
        // Otherwise its last page could arrive in the empty catalog.
        let _no_sync = self.syncing.lock().await;
        self.client.logout();
        self.change_document(|document| *document = UsdbDocument::default());
        if let Err(e) = self.catalog.clear() {
            log::warn!("The USDB catalog could not be cleared: {e}");
        }

        self.tell(UsdbEvent::Online(false));
        self.tell(UsdbEvent::CatalogChanged);
        self.set_status(UsdbStatus::Disconnected);
    }

    /// The text of a USDB song: from disk, else fetched (logging in if needed) and kept. A text on disk that is older than
    /// the song's last change on USDB (`usdb_mtime`, from the catalog) is fetched again — otherwise a song fixed there
    /// would keep its old text — but still used if that fails.
    pub async fn song_txt(&self, song_id: i32, usdb_mtime: Option<i64>) -> Result<String, UsdbError> {
        let stored = self.texts.read(song_id);
        let is_current = |written: i64| written >= usdb_mtime.unwrap_or_default();
        match stored {
            Some((text, written)) if is_current(written) => Ok(text),
            Some((text, _)) => Ok(self.download_txt(song_id).await.unwrap_or_else(|e| {
                log::warn!("USDB song {song_id} changed there, but its new text could not be fetched: {e}");
                text
            })),
            None => self.download_txt(song_id).await,
        }
    }

    /// Fetches a song text and keeps it on disk.
    pub async fn download_txt(&self, song_id: i32) -> Result<String, UsdbError> {
        self.ensure_logged_in().await?;
        let text = self.client.song_txt(song_id).await?;
        self.texts.write(song_id, &text).map_err(|e| UsdbError { message: e.to_string().into(), source: Some(e.into()) })?;
        Ok(text)
    }

    async fn ensure_logged_in(&self) -> Result<(), UsdbError> {
        if self.is_connected() {
            return Ok(());
        }

        let (username, password) = self.credentials().ok_or_else(not_connected)?;
        let _logging_in = self.logging_in.lock().await;
        if !self.is_connected() && !self.client.login(&username, &password).await? {
            return Err(login_rejected());
        }

        self.tell(UsdbEvent::Online(true));
        Ok(())
    }

    fn credentials(&self) -> Option<(String, String)> {
        let UsdbDocument { username, password, .. } = self.state().document.clone();
        Some((username.filter(|text| !text.is_empty())?, password.filter(|text| !text.is_empty())?))
    }

    fn change_document(&self, change: impl FnOnce(&mut UsdbDocument)) {
        let mut state = self.state();
        change(&mut state.document);
        // It still counts until the app closes.
        if let Err(e) = state.document.save(&self.settings) {
            log::warn!("The USDB account could not be saved: {e}");
        }
    }

    fn set_status(&self, status: UsdbStatus) {
        self.state().status = status;
        self.texts.changes().tell();
        self.tell(UsdbEvent::Changed);
    }

    fn tell(&self, event: UsdbEvent) {
        (self.on_event)(event);
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn catalog_failed(error: uk_core::songs::StoreError) -> UsdbError {
    UsdbError { message: error.to_string().into(), source: Some(error) }
}

struct ScopeEnd<F: FnMut()>(F);

/// Calls `end` when the returned value is dropped.
fn scope_end<F: FnMut()>(end: F) -> ScopeEnd<F> {
    ScopeEnd(end)
}

impl<F: FnMut()> Drop for ScopeEnd<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}
