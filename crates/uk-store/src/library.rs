use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use uk_core::localization::text;
use uk_core::songs::{Song, SongRepository, SongSource, StoreError, UsdbCatalog, UsdbCatalogEntry, source_availability};

use crate::chart_file::{misses_a_file, parse_chart};
use crate::documents::{Document, SourcesDocument};
use crate::folder_scanner::{ScanError, ScanProgress, is_text_file, scan_folder};
use crate::folder_watcher::{Burst, BurstTiming, FolderNews, FolderWatcher};
use crate::{ChartChanges, JsonSettingsStore, SqliteSongRepository};

/// What the app does when something in the library changed. Called on the library's own thread or on the thread of the
/// call that caused it, never while the library is locked: it may call the library.
pub type OnLibraryEvent = Box<dyn Fn(LibraryEvent) + Send + Sync>;

#[derive(Debug, Clone, PartialEq)]
pub enum LibraryEvent {
    /// [`Library::songs`] or [`Library::sources`] is another one.
    Changed,
    /// Single songs changed on disk; [`Library::songs`] has the new state already.
    ChartsChanged(ChartChanges),
    /// A source can be used or cannot any more: the greying of its songs follows ([`Library::is_available`]).
    AvailabilityChanged,
    /// Tell the DJ: a folder is not there (a drive unplugged) and its songs are greyed. `at_start`: it was missing when
    /// the app started, so the DJ knows before the party.
    SourceMissing { label: String, songs: usize, at_start: bool },
    /// Tell the DJ: a folder is back and its songs can be used. `rescanned`: changes made elsewhere are in the library.
    SourceReturned { label: String, songs: usize, rescanned: bool },
    /// Changes in this folder will not show up by themselves (a network drive, or the system's limit of watched folders).
    WatchFailed { label: String },
}

#[derive(Debug, Clone, Copy)]
pub struct LibraryTiming {
    /// How often to check that the song folders are there.
    pub check_every: Duration,
    pub burst: BurstTiming,
}

impl Default for LibraryTiming {
    fn default() -> Self {
        Self { check_every: Duration::from_secs(5), burst: BurstTiming::default() }
    }
}

/// The song sources and their songs. The songs are in the database, so the library is complete right after a start without
/// a scan; from then on it follows the folders by itself.
pub struct Library {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

struct Shared {
    settings: JsonSettingsStore,
    repository: SqliteSongRepository,
    usdb: Arc<dyn UsdbCatalog>,
    on_event: OnLibraryEvent,
    state: Mutex<State>,
    /// One scan or update from disk at a time, so an update cannot be overwritten by a scan that read the file before.
    scanning: Mutex<()>,
    /// Held while rows are written and read back.
    writing: Mutex<()>,
    watchers: Mutex<HashMap<String, Watch>>,
    to_worker: Sender<Message>,
    stopping: AtomicBool,
}

struct State {
    document: SourcesDocument,
    local: Vec<Song>,
    usdb: Vec<Song>,
    /// What [`Library::songs`] returns: the songs of all sources that are on.
    songs: Arc<Vec<Song>>,
    unavailable: HashSet<String>,
    usdb_online: bool,
}

enum Watch {
    Running { _watcher: FolderWatcher },
    Failed,
}

enum Message {
    News { source_id: String, news: FolderNews },
    Rescan { source_id: String },
    Stop,
}

impl Library {
    /// Loads sources and songs and starts following the folders.
    pub fn open(
        settings: JsonSettingsStore,
        repository: SqliteSongRepository,
        usdb: Arc<dyn UsdbCatalog>,
        timing: LibraryTiming,
        on_event: OnLibraryEvent,
    ) -> Result<Self, StoreError> {
        let mut state = State {
            document: SourcesDocument::load(&settings),
            local: repository.all()?,
            usdb: usdb_songs(usdb.as_ref())?,
            songs: Arc::default(),
            unavailable: HashSet::new(),
            usdb_online: false,
        };
        state.merge();
        log::info!(
            "Library: {} songs from {} sources + {} USDB",
            state.local.len(),
            state.document.sources.len(),
            state.usdb.len()
        );
        let (to_worker, inbox) = mpsc::channel();
        let shared = Arc::new(Shared {
            settings,
            repository,
            usdb,
            on_event,
            state: Mutex::new(state),
            scanning: Mutex::default(),
            writing: Mutex::default(),
            watchers: Mutex::default(),
            to_worker,
            stopping: AtomicBool::new(false),
        });
        // Now, so that nobody sees the songs of a missing drive as playable for a moment.
        let missing = shared.missing_sources();
        shared.state().unavailable = missing;
        let worker = thread::Builder::new().name("library".into()).spawn({
            let shared = shared.clone();
            move || shared.work(&inbox, timing)
        })?;
        Ok(Self { shared, worker: Some(worker) })
    }

    /// The songs of all sources that are on: local ones by artist and title, then USDB's.
    pub fn songs(&self) -> Arc<Vec<Song>> {
        self.shared.state().songs.clone()
    }

    pub fn sources(&self) -> Vec<SongSource> {
        self.shared.state().document.sources.clone()
    }

    /// USDB songs in the library — 0 while USDB is switched off.
    pub fn usdb_count(&self) -> usize {
        let state = self.shared.state();
        if state.document.usdb_hidden { 0 } else { state.usdb.len() }
    }

    pub fn usdb_enabled(&self) -> bool {
        !self.shared.state().document.usdb_hidden
    }

    /// Off leaves the USDB songs out of the library, the source filter and the songbook without logging out.
    pub fn set_usdb_enabled(&self, enabled: bool) -> Result<(), StoreError> {
        self.shared.change_document(|document| document.usdb_hidden = !enabled)?;
        self.shared.tell(LibraryEvent::Changed);
        Ok(())
    }

    /// Songs of this source can be played, as of the last check.
    pub fn is_available(&self, source_id: &str) -> bool {
        let state = self.shared.state();
        if source_id == UsdbCatalogEntry::SOURCE_ID { state.usdb_online } else { !state.unavailable.contains(source_id) }
    }

    /// Looks at the folder right now: a drive pulled a second ago must count, too.
    pub fn is_reachable_now(&self, source_id: &str) -> bool {
        self.shared.folder_of(source_id).is_none_or(|folder| folder.is_dir())
    }

    /// Changes in this folder show up by themselves. `false`: switched off, not there, or
    /// [`LibraryEvent::WatchFailed`].
    pub fn is_watched(&self, source_id: &str) -> bool {
        matches!(lock(&self.shared.watchers).get(source_id), Some(Watch::Running { .. }))
    }

    /// Why a song that is not available cannot be played (USDB offline, drive not connected).
    pub fn unavailable_tip(&self, song: &Song) -> String {
        if song.usdb_id.is_some() {
            text::get("library.usdb_offline", "Offline — USDB songs need the internet")
        } else {
            source_availability::not_connected(&self.source_label(&song.source_id))
        }
    }

    pub fn source_label(&self, source_id: &str) -> String {
        if source_id == UsdbCatalogEntry::SOURCE_ID { "USDB".to_owned() } else { self.shared.label_of(source_id) }
    }

    /// Local songs of a source, also while it is off.
    pub fn count_for(&self, source_id: &str) -> Result<usize, StoreError> {
        self.shared.repository.count_by_source(source_id)
    }

    /// USDB songs need a live session to fetch their text; without one they are greyed like those of an unplugged drive.
    pub fn set_usdb_online(&self, online: bool) {
        if std::mem::replace(&mut self.shared.state().usdb_online, online) != online {
            self.shared.tell(LibraryEvent::AvailabilityChanged);
        }
    }

    /// Reads the USDB catalog again, after a sync or a logout.
    pub fn refresh_usdb(&self) -> Result<(), StoreError> {
        let songs = usdb_songs(self.shared.usdb.as_ref())?;
        {
            let mut state = self.shared.state();
            state.usdb = songs;
            state.merge();
        }

        self.shared.tell(LibraryEvent::Changed);
        Ok(())
    }

    /// A folder that is off leaves the library and the source filter. Switched on, its songs are there at once, and a
    /// rescan in the background finds what changed meanwhile.
    pub fn set_enabled(&self, source_id: &str, enabled: bool) -> Result<(), StoreError> {
        self.shared.change_document(|document| {
            document.sources.iter_mut().filter(|source| source.id == source_id).for_each(|source| source.enabled = enabled);
        })?;
        self.shared.check_quietly();
        self.shared.tell(LibraryEvent::Changed);
        if enabled {
            let _ = self.shared.to_worker.send(Message::Rescan { source_id: source_id.to_owned() });
        }

        Ok(())
    }

    /// Adds a folder and scans it, unless it is a source already. Cancelled or failed, the folder is still a source.
    pub fn add_local_folder(
        &self,
        folder: &Path,
        on_progress: impl FnMut(ScanProgress),
        cancelled: &AtomicBool,
    ) -> Result<(), StoreError> {
        let folder = std::path::absolute(folder)?;
        let is_same = |source: &SongSource| {
            source.path.as_deref().is_some_and(|path| std::path::absolute(path).is_ok_and(|path| path == folder))
        };
        if self.sources().iter().any(is_same) {
            log::info!("Source already present: {}", folder.display());
            return Ok(());
        }

        let path = folder.to_str().ok_or_else(|| format!("{} is not a valid name", folder.display()))?;
        let source = SongSource::local_folder(new_source_id()?, path);
        let id = source.id.clone();
        self.shared.change_document(|document| document.sources.push(source))?;
        // Before the scan, so that no change falls between the two.
        self.shared.check_quietly();
        self.shared.tell(LibraryEvent::Changed);
        self.rescan(&id, on_progress, cancelled)
    }

    /// Reads all charts of a source again. An error ([`ScanError`] among them) leaves its songs as they were.
    pub fn rescan(
        &self,
        source_id: &str,
        on_progress: impl FnMut(ScanProgress),
        cancelled: &AtomicBool,
    ) -> Result<(), StoreError> {
        self.shared.rescan(source_id, on_progress, cancelled)
    }

    pub fn remove_source(&self, source_id: &str) -> Result<(), StoreError> {
        self.shared.change_document(|document| document.sources.retain(|source| source.id != source_id))?;
        {
            let _writing = lock(&self.shared.writing);
            self.shared.repository.remove_source(source_id)?;
            self.shared.reload()?;
        }

        self.shared.check_quietly();
        self.shared.tell(LibraryEvent::Changed);
        Ok(())
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        self.shared.stopping.store(true, Ordering::Relaxed);
        let _ = self.shared.to_worker.send(Message::Stop);
        // On its own thread (dropped by the callback) it ends right after this.
        if let Some(worker) = self.worker.take().filter(|worker| worker.thread().id() != thread::current().id()) {
            let _ = worker.join();
        }

        lock(&self.shared.watchers).clear();
    }
}

impl State {
    fn merge(&mut self) {
        let off: HashSet<&str> = self.document.sources.iter().filter(|s| !s.enabled).map(|s| s.id.as_str()).collect();
        let local = self.local.iter().filter(|song| !off.contains(song.source_id.as_str()));
        let usdb = self.usdb.iter().filter(|_| !self.document.usdb_hidden);
        self.songs = Arc::new(local.chain(usdb).cloned().collect());
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    fn tell(&self, event: LibraryEvent) {
        (self.on_event)(event);
    }

    /// Saves the changed sources; if that fails, nothing has changed.
    fn change_document(&self, change: impl FnOnce(&mut SourcesDocument)) -> Result<(), StoreError> {
        let mut state = self.state();
        let mut document = state.document.clone();
        change(&mut document);
        document.save(&self.settings)?;
        state.document = document;
        state.merge();
        Ok(())
    }

    fn folder_of(&self, source_id: &str) -> Option<PathBuf> {
        self.state().document.sources.iter().find(|s| s.id == source_id)?.path.as_deref().map(PathBuf::from)
    }

    fn label_of(&self, source_id: &str) -> String {
        let state = self.state();
        state.document.sources.iter().find(|s| s.id == source_id).map_or(source_id, |s| &s.label).to_owned()
    }

    /// The song folders that are on.
    fn folders(&self) -> Vec<(String, PathBuf)> {
        let state = self.state();
        let on = state.document.sources.iter().filter(|source| source.enabled);
        on.filter_map(|source| Some((source.id.clone(), source.path.as_deref()?.into()))).collect()
    }

    fn count(&self, source_id: &str) -> usize {
        self.repository.count_by_source(source_id).unwrap_or_default()
    }

    /// Reads the songs after a write. The caller holds `writing`.
    fn reload(&self) -> Result<(), StoreError> {
        let local = self.repository.all()?;
        let mut state = self.state();
        state.local = local;
        state.merge();
        Ok(())
    }

    // --- Scans and single changes ---

    fn rescan(&self, source_id: &str, on_progress: impl FnMut(ScanProgress), cancelled: &AtomicBool) -> Result<(), StoreError> {
        {
            let _scanning = lock(&self.scanning);
            let Some(folder) = self.folder_of(source_id) else { return Ok(()) };
            let songs = scan_folder(source_id, &folder, on_progress, cancelled)?;
            let _writing = lock(&self.writing);
            // Removed while its folder was scanned, or nothing new.
            if self.folder_of(source_id).is_none() || self.holds_exactly(source_id, &songs) {
                return Ok(());
            }

            self.repository.replace_source(source_id, &songs)?;
            self.reload()?;
        }

        self.tell(LibraryEvent::Changed);
        Ok(())
    }

    fn holds_exactly(&self, source_id: &str, songs: &[Song]) -> bool {
        let scanned: HashMap<&str, &Song> = songs.iter().map(|song| (song.id.as_str(), song)).collect();
        let state = self.state();
        let mut held = state.local.iter().filter(|song| song.source_id == source_id);
        held.clone().count() == scanned.len() && held.all(|song| scanned.get(song.id.as_str()) == Some(&song))
    }

    /// A rescan nobody asked for; returns whether it worked.
    fn rescan_in_background(&self, source_id: &str) -> bool {
        match self.rescan(source_id, |_| {}, &self.stopping) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("Rescan of {} failed: {e}", self.label_of(source_id));
                false
            }
        }
    }

    fn look_again(&self, source_id: &str, paths: &BTreeSet<PathBuf>) -> Result<(), StoreError> {
        let changes = {
            let _scanning = lock(&self.scanning);
            let Some(folder) = self.folder_of(source_id) else { return Ok(()) };
            let changes = self.changes_at(source_id, paths)?;
            // With the folder itself gone, nothing was deleted: its songs wait greyed for the drive.
            if changes.is_empty() || !folder.is_dir() {
                return Ok(());
            }

            let _writing = lock(&self.writing);
            if self.folder_of(source_id).is_none() {
                return Ok(());
            }

            self.repository.apply(&changes)?;
            self.reload()?;
            changes
        };
        log::info!("Library: {} songs updated, {} removed", changes.updated.len(), changes.removed.len());
        self.tell(LibraryEvent::ChartsChanged(changes));
        Ok(())
    }

    /// Compares the library with the disk at `paths`.
    fn changes_at(&self, source_id: &str, paths: &BTreeSet<PathBuf>) -> Result<ChartChanges, StoreError> {
        let mut known = HashMap::new();
        let mut found = HashMap::new();
        let (files, charts): (Vec<&PathBuf>, Vec<&PathBuf>) = paths.iter().partition(|p| !is_text_file(p) && p.is_file());
        let waiting = self.charts_waiting_beside(source_id, &files);
        for path in charts.into_iter().chain(&waiting) {
            let now = match charts_at(source_id, path, &self.stopping) {
                Ok(songs) => songs,
                Err(e) => {
                    log::warn!("Cannot read {}: {e}", path.display());
                    continue;
                }
            };
            known.extend(self.repository.at_or_below(source_id, path)?.into_iter().map(|song| (song.id.clone(), song)));
            found.extend(now.into_iter().map(|song| (song.id.clone(), song)));
        }

        let mut removed: Vec<String> = known.keys().filter(|id| !found.contains_key(*id)).cloned().collect();
        let mut updated: Vec<Song> = found.into_iter().filter(|(id, song)| known.get(id) != Some(song)).map(|f| f.1).collect();
        removed.sort();
        updated.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(ChartChanges { updated, removed })
    }

    /// The charts that miss a file, in the folders of these new files: one of them may be it, in another case.
    fn charts_waiting_beside(&self, source_id: &str, files: &[&PathBuf]) -> Vec<PathBuf> {
        let folders: HashSet<&Path> = files.iter().filter_map(|file| file.parent()).collect();
        if folders.is_empty() {
            return Vec::new();
        }

        let beside = |song: &&Song| {
            let chart = song.txt_path.as_deref().map(Path::new);
            song.source_id == source_id && chart.and_then(Path::parent).is_some_and(|folder| folders.contains(folder))
        };
        let songs: Vec<Song> = self.state().local.iter().filter(beside).cloned().collect();
        songs.into_iter().filter(misses_a_file).filter_map(|song| song.txt_path).map(PathBuf::from).collect()
    }

    // --- Availability ---

    /// Which song folders that are on cannot be used now.
    fn missing_sources(&self) -> HashSet<String> {
        self.folders().into_iter().filter(|(id, folder)| !self.is_there(id, folder)).map(|(id, _)| id).collect()
    }

    /// An empty folder the library knows songs of is a mount point without its drive.
    fn is_there(&self, source_id: &str, folder: &Path) -> bool {
        match fs::read_dir(folder) {
            Ok(mut entries) => entries.next().is_some() || self.count(source_id) == 0,
            Err(_) => false,
        }
    }

    /// Updates availability and watches without telling the DJ: they caused the change themselves.
    fn check_quietly(&self) {
        let missing = self.missing_sources();
        let before = std::mem::replace(&mut self.state().unavailable, missing.clone());
        if before != missing {
            self.tell(LibraryEvent::AvailabilityChanged);
        }

        self.update_watchers();
    }

    /// A drive that went away: told, its songs greyed. One that came back: rescanned (songs added or fixed elsewhere
    /// meanwhile), then told.
    fn check(&self) {
        let missing = self.missing_sources();
        let before = std::mem::replace(&mut self.state().unavailable, missing.clone());
        let change = source_availability::diff(&before, &missing);
        let newly_watched = self.update_watchers();
        if before != missing {
            log::info!("Song folders: {} gone, {} back", change.went_away.len(), change.came_back.len());
            self.tell(LibraryEvent::AvailabilityChanged);
        }

        for id in &change.went_away {
            self.tell(LibraryEvent::SourceMissing { label: self.label_of(id), songs: self.count(id), at_start: false });
        }

        let on: HashSet<String> = self.folders().into_iter().map(|(id, _)| id).collect();
        for id in change.came_back.iter().filter(|id| on.contains(*id)) {
            let rescanned = self.rescan_in_background(id);
            self.tell(LibraryEvent::SourceReturned { label: self.label_of(id), songs: self.count(id), rescanned });
        }

        // Nobody watched for a while, although the folder never looked missing (moved away and back between two checks).
        for id in newly_watched.iter().filter(|id| !change.came_back.contains(id)) {
            self.rescan_in_background(id);
        }
    }

    /// Watches every folder that is on and there, and no other. Returns the newly watched sources.
    fn update_watchers(&self) -> Vec<String> {
        let unavailable = self.state().unavailable.clone();
        let folders: HashMap<String, PathBuf> = self.folders().into_iter().filter(|(id, _)| !unavailable.contains(id)).collect();
        let mut watchers = lock(&self.watchers);
        watchers.retain(|id, _| folders.contains_key(id));
        let mut started = Vec::new();
        let mut failed = Vec::new();
        for (id, folder) in folders {
            if watchers.contains_key(&id) {
                continue;
            }

            let to_worker = self.to_worker.clone();
            let source_id = id.clone();
            let on_news = move |news| {
                let _ = to_worker.send(Message::News { source_id: source_id.clone(), news });
            };
            let watch = match FolderWatcher::start(&folder, on_news) {
                Ok(watcher) => {
                    started.push(id.clone());
                    Watch::Running { _watcher: watcher }
                }
                Err(e) => {
                    log::warn!("Changes in {} will not be noticed: {e}", folder.display());
                    failed.push(id.clone());
                    Watch::Failed
                }
            };
            watchers.insert(id, watch);
        }

        drop(watchers);
        for id in failed {
            self.tell(LibraryEvent::WatchFailed { label: self.label_of(&id) });
        }

        started
    }

    // --- The library's thread ---

    fn work(&self, inbox: &Receiver<Message>, timing: LibraryTiming) {
        self.begin();
        let mut burst = Burst::new(timing.burst);
        let mut next_check = Instant::now() + timing.check_every;
        loop {
            // What happened in the folders goes before the check: a folder just emptied is not a missing drive.
            let wake_at = burst.due_at().unwrap_or(next_check);
            match inbox.recv_timeout(wake_at.saturating_duration_since(Instant::now())) {
                Ok(Message::News { source_id, news: FolderNews::Touched(paths) }) => {
                    burst.add(Instant::now(), &source_id, Some(paths));
                }
                Ok(Message::News { source_id, news: FolderNews::Everything }) => burst.add(Instant::now(), &source_id, None),
                Ok(Message::News { source_id, news: FolderNews::RootGone }) => {
                    lock(&self.watchers).remove(&source_id);
                    next_check = Instant::now();
                }
                Ok(Message::Rescan { source_id }) => {
                    if self.is_usable(&source_id) {
                        self.rescan_in_background(&source_id);
                    }
                }
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }

            let now = Instant::now();
            if burst.due_at().is_some_and(|due| due <= now) {
                for (source_id, paths) in burst.take() {
                    self.catch_up(&source_id, paths);
                }
            } else if burst.due_at().is_none() && next_check <= now {
                self.check();
                next_check = Instant::now() + timing.check_every;
            }
        }
    }

    fn begin(&self) {
        let unavailable = self.state().unavailable.clone();
        for id in &unavailable {
            self.tell(LibraryEvent::SourceMissing { label: self.label_of(id), songs: self.count(id), at_start: true });
        }

        self.update_watchers();
        for (id, _) in self.folders() {
            // Only the files have what an upgraded library lacks, and folders from an import were never scanned.
            let scan = self.repository.needs_rescan() || self.count(&id) == 0;
            if scan && self.is_usable(&id) {
                self.rescan_in_background(&id);
            }
        }
    }

    fn is_usable(&self, source_id: &str) -> bool {
        let state = self.state();
        !state.unavailable.contains(source_id) && state.document.sources.iter().any(|s| s.id == source_id && s.enabled)
    }

    fn catch_up(&self, source_id: &str, paths: Option<BTreeSet<PathBuf>>) {
        let Some(paths) = paths else {
            self.rescan_in_background(source_id);
            return;
        };
        if let Err(e) = self.look_again(source_id, &paths) {
            log::warn!("The library could not follow a change in {}: {e}", self.label_of(source_id));
        }
    }
}

/// The songs at a path, which is a chart, a folder or gone.
fn charts_at(source_id: &str, path: &Path, stopping: &AtomicBool) -> io::Result<Vec<Song>> {
    match fs::metadata(path) {
        Ok(_) if !is_named_so(path) => Ok(Vec::new()),
        Ok(file) if file.is_dir() => match scan_folder(source_id, path, |_| {}, stopping) {
            Ok(songs) => Ok(songs),
            Err(ScanError::FolderMissing) => Ok(Vec::new()),
            Err(e @ ScanError::Cancelled) => Err(io::Error::other(e)),
        },
        Ok(_) if is_text_file(path) => match parse_chart(source_id, path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            song => Ok(song.ok().flatten().into_iter().collect()),
        },
        Ok(_) => Ok(Vec::new()),
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// `false`: it exists only in other letter case. On Windows and macOS the old name of a file renamed from "a.txt" to
/// "A.txt" still opens it.
fn is_named_so(path: &Path) -> bool {
    if cfg!(not(any(windows, target_os = "macos"))) {
        return true;
    }

    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else { return true };
    fs::read_dir(folder).is_ok_and(|mut entries| entries.any(|entry| entry.is_ok_and(|entry| entry.file_name() == name)))
}

fn usdb_songs(catalog: &dyn UsdbCatalog) -> Result<Vec<Song>, StoreError> {
    Ok(catalog.all()?.iter().map(UsdbCatalogEntry::to_song).collect())
}

/// 32 hexadecimal digits, as Ultrastar DJ's.
fn new_source_id() -> Result<String, StoreError> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
