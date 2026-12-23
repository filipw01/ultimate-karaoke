use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::watch;
use uk_core::songs::usdb_text_files::{DownloadPlan, Wanted, to_fetch};
use uk_core::songs::{StoreError, UsdbCatalog, UsdbCatalogEntry, UsdbClient, UsdbError, UsdbTextsMode};

use crate::client::answered;
use crate::{UsdbService, UsdbTextStore};

/// Called on the downloader's task.
pub type OnDownloadProgress = Box<dyn Fn(TextsProgress) + Send + Sync>;

#[derive(Debug, Clone, Copy)]
pub struct DownloadPace {
    /// Between two downloads. USDB is run by volunteers: 1.5 s are about 2,400 songs an hour.
    pub gap: Duration,
    /// After a failure of the network, before trying again.
    pub retry_after: Duration,
}

impl Default for DownloadPace {
    fn default() -> Self {
        Self { gap: Duration::from_millis(1500), retry_after: Duration::from_secs(60) }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextsProgress {
    /// How many texts the mode wants on disk (0: nothing to download in this mode).
    pub target: usize,
    /// How many of those are on disk and current.
    pub done: usize,
    /// Downloading right now (not waiting, not finished).
    pub is_active: bool,
    /// For what is left, at this pace.
    pub remaining: Duration,
}

impl TextsProgress {
    pub fn is_complete(&self) -> bool {
        self.target > 0 && self.done >= self.target
    }

    pub fn percent(&self) -> f64 {
        if self.target > 0 { (100.0 * self.done as f64 / self.target as f64).min(100.0) } else { 100.0 }
    }

    /// "0.4 %" in the first tenth (whole numbers would stay at 0 % for an hour), then "43 %"; 100 % only at the end.
    pub fn percent_text(&self) -> String {
        match if self.is_complete() { 100.0 } else { self.percent().min(99.9) } {
            early if early < 10.0 => format!("{:.1} %", (early * 10.0).floor() / 10.0),
            later => format!("{:.0} %", later.floor()),
        }
    }
}

/// Downloads the song texts the host wants offline (favourites, or all) while the app is open, one at a time with a pause
/// after each: all 28,000 take about 12 hours. Only what is missing or has changed on USDB is fetched, so it goes on
/// where it stopped. It waits while offline, logged out, paused, or while the catalog syncs.
pub struct UsdbTextDownloader<C> {
    usdb: Arc<UsdbService<C>>,
    texts: Arc<UsdbTextStore>,
    catalog: Arc<dyn UsdbCatalog>,
    pace: DownloadPace,
    on_progress: OnDownloadProgress,
    favourites: Mutex<HashSet<i32>>,
    progress: Mutex<TextsProgress>,
}

/// So many songs without a text in a row are no deleted songs but an expired session.
const SUSPICIOUS: usize = 5;

impl<C: UsdbClient> UsdbTextDownloader<C> {
    pub fn new(
        usdb: Arc<UsdbService<C>>,
        texts: Arc<UsdbTextStore>,
        catalog: Arc<dyn UsdbCatalog>,
        pace: DownloadPace,
        on_progress: OnDownloadProgress,
    ) -> Self {
        Self { usdb, texts, catalog, pace, on_progress, favourites: Mutex::default(), progress: Mutex::default() }
    }

    pub fn progress(&self) -> TextsProgress {
        *lock(&self.progress)
    }

    /// The host's favourites, of which only the USDB songs count: at the start and whenever a mark changes.
    pub fn set_favourites<'a>(&self, song_ids: impl IntoIterator<Item = &'a str>) {
        let favourites: HashSet<i32> = song_ids.into_iter().filter_map(usdb_id_of).collect();
        if std::mem::replace(&mut *lock(&self.favourites), favourites.clone()) != favourites {
            self.texts.changes().tell();
        }
    }

    /// Runs until dropped.
    pub async fn run(&self) {
        let mut changes = self.texts.changes().watch();
        // Songs USDB has no text for (deleted there): not asked again until the next start.
        let mut without_text = HashSet::new();
        loop {
            changes.borrow_and_update();
            match self.download_what_is_missing(&changes, &mut without_text).await {
                Ok(()) => {
                    self.report(TextsProgress { is_active: false, ..self.progress() });
                    if changes.changed().await.is_err() {
                        return;
                    }
                }
                Err(e) => {
                    log::warn!("USDB song texts: download paused ({e}), trying again in a minute");
                    self.report(TextsProgress { is_active: false, ..self.progress() });
                    changes.borrow_and_update();
                    pause(self.pace.retry_after, &changes).await;
                }
            }
        }
    }

    fn can_run(&self) -> bool {
        self.texts.mode() != UsdbTextsMode::Loaded
            && !self.texts.is_paused()
            && self.usdb.is_connected()
            && !self.usdb.is_syncing()
            && !self.usdb.is_internet_missing()
    }

    async fn download_what_is_missing(
        &self,
        changes: &watch::Receiver<u64>,
        without_text: &mut HashSet<i32>,
    ) -> Result<(), StoreError> {
        // Every page of a sync is a change; the plan is made when all are there.
        if self.usdb.is_syncing() {
            return Ok(());
        }

        let plan = self.plan(without_text.clone()).await?;
        let mut progress = self.progress_of(plan.target, plan.target - plan.ids.len(), false);
        self.report(progress);
        if plan.ids.is_empty() || !self.can_run() {
            return Ok(());
        }

        log::info!("USDB song texts: {} to download ({:?})", plan.ids.len(), self.texts.mode());
        let mut in_a_row = Vec::new();
        for id in plan.ids {
            if changes.has_changed().unwrap_or(true) || !self.can_run() {
                return Ok(());
            }

            self.report(TextsProgress { is_active: true, ..progress });
            match self.usdb.download_txt(id).await {
                Ok(_) => {
                    in_a_row.clear();
                    progress = self.progress_of(progress.target, progress.done + 1, true);
                }
                // USDB answered, only not with a text: on with the next song.
                Err(UsdbError { source: None, message }) if self.usdb.is_connected() => {
                    log::info!("USDB song {id} skipped: {message}");
                    without_text.insert(id);
                    in_a_row.push(id);
                    progress = self.progress_of(progress.target - 1, progress.done, true);
                    if in_a_row.len() >= SUSPICIOUS {
                        without_text.retain(|id| !in_a_row.contains(id));
                        self.usdb.auto_connect().await;
                        return Err(answered("no texts for several songs in a row, logged in again".to_owned()).into());
                    }
                }
                Err(e) => return Err(e.into()),
            }

            self.report(progress);
            pause(self.pace.gap, changes).await;
        }

        log::info!("USDB song texts: all {} on this computer", progress.target);
        Ok(())
    }

    /// Reads the catalog and looks at every file, so on a thread of its own.
    async fn plan(&self, without_text: HashSet<i32>) -> Result<DownloadPlan, StoreError> {
        let mode = self.texts.mode();
        if mode == UsdbTextsMode::Loaded {
            return Ok(DownloadPlan::default());
        }

        let (catalog, texts, favourites) = (self.catalog.clone(), self.texts.clone(), lock(&self.favourites).clone());
        tokio::task::spawn_blocking(move || {
            let entries = catalog.all()?.into_iter().filter(|entry| !without_text.contains(&entry.song_id));
            let wanted = entries.map(|entry| Wanted { id: entry.song_id, usdb_mtime: entry.usdb_mtime });
            Ok(to_fetch(wanted, &texts.on_disk(), mode, &favourites))
        })
        .await?
    }

    fn progress_of(&self, target: usize, done: usize, is_active: bool) -> TextsProgress {
        let left = u32::try_from(target.saturating_sub(done)).unwrap_or(u32::MAX);
        TextsProgress { target, done, is_active, remaining: self.pace.gap * left }
    }

    fn report(&self, progress: TextsProgress) {
        if std::mem::replace(&mut *lock(&self.progress), progress) != progress {
            (self.on_progress)(progress);
        }
    }
}

/// Cut short by a change (pause button, mode, sync), which `changes` still reports afterwards.
async fn pause(duration: Duration, changes: &watch::Receiver<u64>) {
    let _ = tokio::time::timeout(duration, changes.clone().changed()).await;
}

fn usdb_id_of(song_id: &str) -> Option<i32> {
    let (source, id) = song_id.split_once("::")?;
    (source == UsdbCatalogEntry::SOURCE_ID && id.bytes().all(|digit| digit.is_ascii_digit())).then(|| id.parse().ok())?
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
