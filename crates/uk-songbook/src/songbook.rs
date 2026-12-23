use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use serde::Serialize;
use uk_core::localization::text;
use uk_core::songbook::best_address;
use uk_store::JsonSettingsStore;
use uk_store::documents::{Document, SongbookDocument, new_pin};

use crate::catalog::CatalogCache;
use crate::opened_page::OpenedPages;
use crate::server::Server;
use crate::song_streams::SongStreams;
use crate::wrong_pins::{PinCheck, WrongPins};
use crate::{PhoneTexts, SongbookBackend, local_addresses};

/// [`Songbook::status`] or an address is another one. Called on whichever thread changed something, never while the songbook
/// is locked.
pub type OnSongbookChanged = Box<dyn Fn() + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongbookStatus {
    pub is_running: bool,
    /// The one it listens on, or will.
    pub port: u16,
    pub pin_enabled: bool,
    pub pin: String,
    pub auto_start: bool,
    /// Guests may ask for songs, not only browse.
    pub requests_open: bool,
    /// Why the last start failed, in the app's language.
    pub error: Option<String>,
}

/// The guests' songbook: its server and its settings. Every phone on the Wi-Fi reaches it, the host's page included.
pub struct Songbook<B> {
    shared: Arc<Shared<B>>,
    /// Held while it starts or stops.
    running: tokio::sync::Mutex<Option<Server>>,
}

pub(crate) struct Shared<B> {
    pub app: Arc<B>,
    pub texts: PhoneTexts,
    pub session: String,
    pub catalog: CatalogCache,
    pub pages: OpenedPages,
    pub songs: SongStreams,
    settings: JsonSettingsStore,
    on_changed: OnSongbookChanged,
    state: Mutex<State>,
    wrong_pins: Mutex<WrongPins>,
    now: Box<dyn Fn() -> Instant + Send + Sync>,
}

struct State {
    document: SongbookDocument,
    /// While it runs.
    port: Option<u16>,
    error: Option<String>,
}

impl<B: SongbookBackend> Songbook<B> {
    pub fn new(app: Arc<B>, texts: PhoneTexts, settings: JsonSettingsStore, on_changed: OnSongbookChanged) -> Self {
        Self::with_clock(app, texts, settings, on_changed, Instant::now)
    }

    /// `now`: for how long a phone has to wait after wrong PINs.
    pub fn with_clock(
        app: Arc<B>,
        texts: PhoneTexts,
        settings: JsonSettingsStore,
        on_changed: OnSongbookChanged,
        now: impl Fn() -> Instant + Send + Sync + 'static,
    ) -> Self {
        let document = SongbookDocument::load(&settings);
        let state = State { document, port: None, error: None };
        let shared = Shared {
            app,
            texts,
            session: format!("{:016x}", getrandom::u64().unwrap_or_default()),
            catalog: CatalogCache::default(),
            pages: OpenedPages::default(),
            songs: SongStreams::default(),
            settings,
            on_changed,
            state: Mutex::new(state),
            wrong_pins: Mutex::default(),
            now: Box::new(now),
        };
        Self { shared: Arc::new(shared), running: tokio::sync::Mutex::default() }
    }

    pub fn status(&self) -> SongbookStatus {
        let State { document, port, error } = &*self.shared.state();
        SongbookStatus {
            is_running: port.is_some(),
            port: port.unwrap_or(document.port),
            pin_enabled: document.pin_enabled,
            pin: document.pin.clone(),
            auto_start: document.auto_start,
            requests_open: !document.requests_closed,
            error: error.clone(),
        }
    }

    /// The addresses on every network this computer is in, for guests who type.
    pub fn urls(&self) -> Vec<String> {
        let port = self.status().port;
        local_addresses().iter().map(|address| format!("http://{}:{port}", address.ip)).collect()
    }

    /// The one for the QR code. `None` while guests cannot reach the songbook: it is off, or this computer is in no network
    /// a phone could be in.
    pub fn guest_url(&self) -> Option<String> {
        let status = self.status();
        if !status.is_running {
            return None;
        }

        best_address(&local_addresses()).map(|ip| format!("http://{ip}:{}", status.port))
    }

    /// When the app starts.
    pub async fn auto_start(&self) {
        if self.status().auto_start {
            self.start().await;
        }
    }

    /// The server runs when this returns, or [`SongbookStatus::error`] says why not.
    pub async fn start(&self) {
        let mut running = self.running.lock().await;
        if running.is_some() {
            return;
        }

        let port = self.shared.state().document.port;
        match Server::start(self.shared.clone(), (Ipv4Addr::UNSPECIFIED, port).into()).await {
            Ok(server) => {
                log::info!("Songbook listening on port {}", server.port);
                self.shared.change(|state| {
                    state.port = Some(server.port);
                    state.error = None;
                });
                *running = Some(server);
            }
            Err(e) => {
                log::warn!("The songbook did not start: {e}");
                let args = [i32::from(port).into(), e.to_string().into()];
                let error = text::format("songbook.cannot_listen", "Cannot listen on port {0}: {1}", &args);
                self.shared.change(|state| state.error = Some(error));
            }
        }
    }

    pub async fn stop(&self) {
        let mut running = self.running.lock().await;
        let Some(server) = running.take() else { return };
        server.stop().await;
        log::info!("Songbook stopped");
        self.shared.change(|state| state.port = None);
    }

    pub fn set_auto_start(&self, on: bool) {
        self.shared.change_document(|document| document.auto_start = on);
    }

    /// Phones feel it at once.
    pub fn set_pin_enabled(&self, on: bool) {
        self.shared.change_document(|document| document.pin_enabled = on);
        self.shared.wrong_pins().forget();
    }

    pub fn regenerate_pin(&self) {
        self.shared.change_document(|document| document.pin = new_pin());
        self.shared.wrong_pins().forget();
    }

    /// Off: guests only browse.
    pub fn set_requests_open(&self, open: bool) {
        self.shared.set_requests_open(open);
    }

    /// Takes effect at the next start. Ports below 1024 belong to the system.
    pub fn set_port(&self, port: u16) {
        self.shared.change_document(|document| document.port = port.max(1024));
    }
}

impl<B> Shared<B> {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state());
        (self.on_changed)();
    }

    fn change_document(&self, change: impl FnOnce(&mut SongbookDocument)) {
        self.change(|state| {
            change(&mut state.document);
            // It still counts until the app closes.
            if let Err(e) = state.document.save(&self.settings) {
                log::warn!("The songbook's settings could not be saved: {e}");
            }
        });
    }

    fn wrong_pins(&self) -> MutexGuard<'_, WrongPins> {
        self.wrong_pins.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the phone at `address` sent the right PIN. `None`: an open party, where none is set.
    pub fn check_pin(&self, address: IpAddr, sent: Option<&str>) -> Option<PinCheck> {
        let pin = self.pin()?;
        Some(self.wrong_pins().check(address, sent, &pin, (self.now)()))
    }

    fn pin(&self) -> Option<String> {
        let document = &self.state().document;
        document.pin_enabled.then(|| document.pin.trim().to_owned()).filter(|pin| !pin.is_empty())
    }

    pub fn requests_open(&self) -> bool {
        !self.state().document.requests_closed
    }

    pub fn set_requests_open(&self, open: bool) {
        self.change_document(|document| document.requests_closed = !open);
    }
}
