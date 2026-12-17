use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::sync::Semaphore;
use tokio_util::task::AbortOnDropHandle;
use uk_core::localization::text;
use uk_core::songbook::best_address;
use uk_store::documents::{Document, SongbookDocument, new_pin};
use uk_store::{JsonSettingsStore, SidecarLocator};

use crate::catalog::CatalogCache;
use crate::server::Server;
use crate::{PhoneTexts, SongbookBackend, Tunnel, TunnelError, local_addresses};

/// Phones that listen at the same time.
const LISTENERS: usize = 8;
const LINK_RETRIES: usize = 3;

/// Called on whichever thread changed something, never while the songbook is locked.
pub type OnSongbookEvent = Box<dyn Fn(SongbookEvent) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongbookEvent {
    /// [`Songbook::status`] or an address is another one.
    Changed,
    /// Tell the DJ: guests cannot reach the songbook any more, and it has given up trying.
    LinkLost,
}

/// How far the public link is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum PublicLink {
    /// The songbook is off, or on the Wi-Fi.
    #[default]
    Off,
    Connecting,
    Reconnecting,
    Open {
        url: String,
    },
    /// `reason` is in the app's language.
    Failed {
        reason: String,
    },
}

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
    /// Guests come through the public link instead of the Wi-Fi.
    pub is_public: bool,
    pub link: PublicLink,
    /// Why the last start failed, in the app's language.
    pub error: Option<String>,
}

/// The guests' songbook: its server, its settings and its public link. One way in at a time: on the Wi-Fi every phone
/// there reaches the server, DJ page included; with the public link only `cloudflared` on this computer does, and there
/// is no DJ page.
pub struct Songbook<B> {
    shared: Arc<Shared<B>>,
    /// Held while it starts or stops.
    running: tokio::sync::Mutex<Option<Running>>,
}

struct Running {
    server: Server,
    _link: Option<AbortOnDropHandle<()>>,
}

pub(crate) struct Shared<B> {
    pub app: Arc<B>,
    pub texts: PhoneTexts,
    pub session: String,
    pub catalog: CatalogCache,
    pub audio_slots: Arc<Semaphore>,
    settings: JsonSettingsStore,
    sidecars: SidecarLocator,
    on_event: OnSongbookEvent,
    state: Mutex<State>,
}

struct State {
    document: SongbookDocument,
    /// While it runs.
    port: Option<u16>,
    link: PublicLink,
    link_retry_delay: Duration,
    error: Option<String>,
}

impl<B: SongbookBackend> Songbook<B> {
    pub fn new(
        app: Arc<B>,
        texts: PhoneTexts,
        settings: JsonSettingsStore,
        sidecars: SidecarLocator,
        on_event: OnSongbookEvent,
    ) -> Self {
        let document = SongbookDocument::load(&settings);
        let state = State { document, port: None, link: PublicLink::Off, link_retry_delay: Duration::from_secs(5), error: None };
        let shared = Shared {
            app,
            texts,
            session: format!("{:016x}", getrandom::u64().unwrap_or_default()),
            catalog: CatalogCache::default(),
            audio_slots: Arc::new(Semaphore::new(LISTENERS)),
            settings,
            sidecars,
            on_event,
            state: Mutex::new(state),
        };
        Self { shared: Arc::new(shared), running: tokio::sync::Mutex::default() }
    }

    pub fn status(&self) -> SongbookStatus {
        let State { document, port, link, error, .. } = &*self.shared.state();
        SongbookStatus {
            is_running: port.is_some(),
            port: port.unwrap_or(document.port),
            pin_enabled: document.pin_enabled,
            pin: document.pin.clone(),
            auto_start: document.auto_start,
            requests_open: !document.requests_closed,
            is_public: document.public_link,
            link: link.clone(),
            error: error.clone(),
        }
    }

    /// The addresses on every network this computer is in, for guests who type.
    pub fn urls(&self) -> Vec<String> {
        let port = self.status().port;
        local_addresses().iter().map(|address| format!("http://{}:{port}", address.ip)).collect()
    }

    /// The one for the QR code. `None` while guests cannot reach the songbook: it is off, its public link is not ready, or
    /// this computer is in no network a phone could be in.
    pub fn guest_url(&self) -> Option<String> {
        let status = self.status();
        if !status.is_running {
            return None;
        }

        if status.is_public {
            let PublicLink::Open { url } = status.link else { return None };
            return Some(url);
        }

        best_address(&local_addresses()).map(|ip| format!("http://{ip}:{}", status.port))
    }

    /// When the app starts.
    pub async fn auto_start(&self) {
        if self.status().auto_start {
            self.start().await;
        }
    }

    /// The server runs when this returns, or [`SongbookStatus::error`] says why not. The public link follows.
    pub async fn start(&self) {
        self.start_in(&mut *self.running.lock().await).await;
    }

    /// Also before the app closes: otherwise `cloudflared` may outlive it.
    pub async fn stop(&self) {
        self.stop_in(&mut *self.running.lock().await).await;
    }

    async fn start_in(&self, running: &mut Option<Running>) {
        if running.is_some() {
            return;
        }

        let (port, is_public) = {
            let document = &self.shared.state().document;
            (document.port, document.public_link)
        };
        let address = if is_public { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        match Server::start(self.shared.clone(), (address, port).into(), !is_public).await {
            Ok(server) => {
                log::info!("Songbook listening on port {}", server.port);
                self.shared.change(|state| {
                    state.port = Some(server.port);
                    state.error = None;
                });
                let link = is_public.then(|| AbortOnDropHandle::new(tokio::spawn(keep_link(self.shared.clone(), server.port))));
                *running = Some(Running { server, _link: link });
            }
            Err(e) => {
                log::warn!("The songbook did not start: {e}");
                let args = [i32::from(port).into(), e.to_string().into()];
                let error = text::format("songbook.cannot_listen", "Cannot listen on port {0}: {1}", &args);
                self.shared.change(|state| state.error = Some(error));
            }
        }
    }

    async fn stop_in(&self, running: &mut Option<Running>) {
        let Some(Running { server, _link }) = running.take() else { return };
        drop(_link);
        server.stop().await;
        log::info!("Songbook stopped");
        self.shared.change(|state| {
            state.port = None;
            state.link = PublicLink::Off;
        });
    }

    /// Public link or Wi-Fi. A running songbook starts again the other way.
    pub async fn set_public(&self, is_public: bool) {
        let mut running = self.running.lock().await;
        if self.status().is_public == is_public {
            return;
        }

        let was_running = running.is_some();
        self.stop_in(&mut running).await;
        self.shared.change_document(|document| document.public_link = is_public);
        if was_running {
            self.start_in(&mut running).await;
        }
    }

    pub fn set_auto_start(&self, on: bool) {
        self.shared.change_document(|document| document.auto_start = on);
    }

    /// The DJ's choice, with the public link too. Phones feel it at once.
    pub fn set_pin_enabled(&self, on: bool) {
        self.shared.change_document(|document| document.pin_enabled = on);
    }

    pub fn regenerate_pin(&self) {
        self.shared.change_document(|document| document.pin = new_pin());
    }

    /// Off: guests only browse.
    pub fn set_requests_open(&self, open: bool) {
        self.shared.set_requests_open(open);
    }

    /// How long it waits before it opens a lost public link again: 5 s, unless a test is in a hurry.
    pub fn set_link_retry_delay(&self, delay: Duration) {
        self.shared.state().link_retry_delay = delay;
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
        (self.on_event)(SongbookEvent::Changed);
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

    /// What phones must send. `None`: an open party.
    pub fn pin(&self) -> Option<String> {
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

/// Opens the public link and, when `cloudflared` ends, opens another one: a few tries, then the DJ has to decide.
async fn keep_link<B>(songbook: Arc<Shared<B>>, port: u16) {
    let show = |link| songbook.change(|state| state.link = link);
    let failed = |reason| PublicLink::Failed { reason };
    let Some(cloudflared): Option<PathBuf> = songbook.sidecars.cloudflared() else {
        show(failed(text::get("songbook.cloudflared_missing", "cloudflared is missing — run scripts/fetch-natives")));
        return;
    };

    show(PublicLink::Connecting);
    let mut retries = 0;
    loop {
        match Tunnel::open(&cloudflared, port).await {
            Ok(mut tunnel) => {
                retries = 0;
                show(PublicLink::Open { url: tunnel.url().to_owned() });
                tunnel.ended().await;
            }
            Err(TunnelError::Stopped) => log::warn!("cloudflared ended without a link"),
            Err(e) => {
                log::warn!("No public link: {e}");
                show(failed(e.to_string()));
                return;
            }
        }

        if retries == LINK_RETRIES {
            show(failed(text::get(
                "songbook.link_lost",
                "The public link was lost — stop and start the songbook, or switch to Wi-Fi.",
            )));
            (songbook.on_event)(SongbookEvent::LinkLost);
            return;
        }

        retries += 1;
        show(PublicLink::Reconnecting);
        let delay = songbook.state().link_retry_delay;
        tokio::time::sleep(delay).await;
    }
}
