//! The orders' way to the engine, the library and the queue of the evening.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;
use uk_core::players::NextSinger;
use uk_songbook::QueueRefused;
use uk_songbook::making::{Failure, Reason};
use uk_store::documents::Document;

use super::{Host, Orders, YoutubeLine};
use crate::creator::CreatorDocument;
use crate::desktop::{Desktop, lock, send};
use crate::engine::EngineState;

pub struct Tv(pub AppHandle);

/// The line has other songs, or waits anew. The seconds are counted down by whoever shows them.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct YoutubeLineChanged(pub YoutubeLine);

// Not on the window's thread, which must never wait for a lock
#[tauri::command(async)]
pub fn youtube_line(orders: State<Arc<Orders>>) -> YoutubeLine {
    orders.youtube_line()
}

/// The first of the line asks YouTube at once. A second time within a minute does nothing.
#[tauri::command(async)]
pub fn ask_youtube_now(orders: State<Arc<Orders>>) {
    orders.ask_now();
}

fn other(said: impl std::fmt::Display) -> Failure {
    Failure::new(Reason::Other, Some(said.to_string()))
}

impl Tv {
    fn desktop(&self) -> &Desktop {
        self.0.state::<Desktop>().inner()
    }
}

impl Host for Tv {
    fn port(&self) -> Option<u16> {
        self.desktop().engine.status().port
    }

    fn start_engine(&self) -> Result<u16, String> {
        let engine = &self.desktop().engine;
        engine.start(&self.0);
        // The Workshop may be starting it already
        while engine.status().state == EngineState::Starting && !self.is_closing() {
            std::thread::sleep(Duration::from_millis(200));
        }
        let status = engine.status();
        status.port.ok_or_else(|| status.error.unwrap_or_else(|| "The engine does not run".into()))
    }

    fn language(&self) -> String {
        CreatorDocument::load(&self.desktop().store).language.unwrap_or_else(|| "en".into())
    }

    fn singer(&self, client: &str) -> Option<String> {
        lock(&self.desktop().party).evening().of_phone_own(client).map(|singer| singer.name.clone())
    }

    // The orders are not in the saved file: nothing to save or to tell the page
    fn name_singers(&self, order: &str, client: &str, singers: &[NextSinger]) -> Result<(), QueueRefused> {
        lock(&self.desktop().party).name_ordered(order, client, singers)
    }

    fn singers(&self, order: &str) -> Vec<NextSinger> {
        lock(&self.desktop().party).ordered(order).to_vec()
    }

    fn forget_singers(&self, order: &str) {
        lock(&self.desktop().party).forget_ordered(order);
    }

    fn check_folder(&self, folder: &Path) -> Result<(), Failure> {
        let sources = self.desktop().library.sources();
        let is_off = |s: &uk_core::songs::SongSource| !s.enabled && s.path.as_deref().is_some_and(|p| Path::new(p) == folder);
        if sources.iter().any(is_off) { Err(Reason::FolderOff.into()) } else { Ok(()) }
    }

    fn publish(&self, folder: &Path, chart: &str, order: &str, client: &str, singer: &str) -> Result<(), Failure> {
        let desktop = self.desktop();
        let library = &desktop.library;
        let find = || library.songs().iter().find(|s| s.txt_path.as_deref() == Some(chart)).cloned();
        if find().is_none() {
            self.check_folder(folder)?;
            let sources = library.sources();
            match sources.iter().find(|s| s.path.as_deref().is_some_and(|p| Path::new(p) == folder)) {
                Some(s) => library.rescan(&s.id, |_| {}, &desktop.closing),
                None => library.add_local_folder(folder, |_| {}, &desktop.closing),
            }
            .map_err(other)?;
        }
        let song = find().ok_or_else(|| other("The chart is not in the library"))?;
        let added =
            desktop.change_party(&self.0, |party| party.queue_ordered(song, order, client, singer).map_err(|e| e.to_string()));
        added.map_err(other)
    }

    fn line_changed(&self, line: YoutubeLine) {
        send(&self.0, YoutubeLineChanged(line));
    }

    fn is_closing(&self) -> bool {
        self.desktop().closing.load(Ordering::Relaxed)
    }
}
