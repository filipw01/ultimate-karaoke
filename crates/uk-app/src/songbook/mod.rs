//! The songbook in the app: what guests and the DJ's phone see of the library and the party, and what they may do with
//! it. Ported from Ultrastar DJ's `SongbookService.cs`; the server, its settings and the public link are `uk-songbook`'s.
//!
//! The app implements [`PartyHost`] over whatever keeps the queue and plays the songs, and tells [`SongbookService`] when
//! the library or the marks change.

mod backend;
mod dj;
mod host;
mod offer;
mod phone_sounds;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use uk_core::localization::text;
use uk_core::screens::SongbookCode;
use uk_songbook::{PhoneTexts, Songbook, SongbookEvent};
use uk_store::{JsonSettingsStore, SidecarLocator};

use crate::Notice;

pub use backend::Backend;
pub use host::{Background, Marks, PartyHost, PartyView, QueueRow, SongLibrary};

/// For the app's windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SongbookNews {
    /// The songbook's status, an address or a setting is another one, also [`SongbookService::code`].
    Changed,
    /// A guest asks for a song.
    NewRequest(Notice),
    /// Guests on the public link cannot reach the songbook any more.
    LinkLost(Notice),
}

type OnNews = Arc<dyn Fn(SongbookNews) + Send + Sync>;

pub struct SongbookService<H> {
    backend: Arc<Backend<H>>,
    songbook: Songbook<Backend<H>>,
}

impl<H: PartyHost> SongbookService<H> {
    /// - `languages`: the folder with the interface's texts, for the phones.
    /// - `previews`: a folder for the phones' song previews; the app may delete what is in it.
    /// - `on_news`: called from any thread, but never while [`PartyHost`] holds its lock.
    pub fn new(
        host: Arc<H>,
        settings: JsonSettingsStore,
        sidecars: SidecarLocator,
        languages: &Path,
        previews: PathBuf,
        on_news: impl Fn(SongbookNews) + Send + Sync + 'static,
    ) -> Self {
        let on_news: OnNews = Arc::new(on_news);
        let backend = Arc::new(Backend::new(host, sidecars.ffmpeg(), previews, on_news.clone()));
        let on_event = move |event| {
            on_news(match event {
                SongbookEvent::Changed => SongbookNews::Changed,
                SongbookEvent::LinkLost => SongbookNews::LinkLost(link_lost()),
            });
        };
        let songbook = Songbook::new(backend.clone(), PhoneTexts::read(languages), settings, sidecars, Box::new(on_event));
        Self { backend, songbook }
    }

    /// Its status, addresses and settings, for the DJ's songbook panel.
    pub fn songbook(&self) -> &Songbook<Backend<H>> {
        &self.songbook
    }

    /// When the app has started, if the DJ wants that.
    pub async fn auto_start(&self) {
        self.songbook.auto_start().await;
    }

    /// Before the app closes: otherwise the public link's program may outlive it.
    pub async fn stop(&self) {
        self.songbook.stop().await;
    }

    /// Songs came, went or changed, or a source was connected or lost: phones fetch the catalog again.
    pub fn library_changed(&self) {
        self.backend.offer.library_changed();
        self.backend.sounds.library_changed();
    }

    /// A mark was set or removed, or a song failed to load or works again.
    pub fn marks_changed(&self) {
        self.backend.offer.marks_changed(&self.backend.host.marks());
    }

    /// What the singers' screens show for guests who want to open it. `None` while nobody can.
    pub fn code(&self) -> Option<SongbookCode> {
        let status = self.songbook.status();
        SongbookCode::new(&self.songbook.guest_url()?, status.pin_enabled.then_some(status.pin))
    }
}

fn link_lost() -> Notice {
    let english = "Guests cannot reach the songbook — switch to Wi-Fi in the Songbook panel, or restart it.";
    Notice::warning(
        text::get("songbook.link_lost_toast", "Public songbook link lost"),
        text::get("songbook.link_lost_toast_detail", english),
    )
}
