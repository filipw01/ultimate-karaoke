//! What the running app holds: library, marks, settings, engine.

use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    atomic::{AtomicBool, Ordering},
};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use uk_app::Said;
use uk_core::game::{Difficulty, Singer};
use uk_core::songs::{Song, SongMark, SongMarks, StoreError, UsdbCatalog};
use uk_store::documents::{AppDocument, Document, MarksDocument};
use uk_store::{
    AppPaths, Database, JsonSettingsStore, Library, LibraryEvent, LibraryTiming, SqliteLoadFailureStore, SqliteSongRepository,
    SqliteUsdbCatalog, import_ultrastar_dj, settings_backup,
};

use crate::engine::EngineControl;
use crate::history::Books;
use crate::library_view::{Column, LibraryQuery, LibraryView, MarkRules, Numbers, QueryResult, SongRows};
use crate::loading::Failures;
use crate::mirrors::NoteBarStyle;
use crate::party::Party;
use crate::songbook;
use crate::sound::sound;
use crate::stage::open_party;
use crate::usdb::{Site, Usdb};

pub struct Desktop {
    pub store: JsonSettingsStore,
    pub library: Library,
    pub usdb: Arc<Usdb>,
    pub failures: Failures,
    pub books: Books,
    pub party: Mutex<Party>,
    pub tv_controls: Mutex<Option<bool>>,
    /// Whom the stage was told last.
    pub told_singers: Mutex<Vec<(Singer, Difficulty)>>,
    /// The microphones a plan gave a singer's name: an unnamed voice there later sings as the microphone again.
    pub named_lanes: Mutex<std::collections::HashSet<i32>>,
    /// What the engine was told last.
    pub told_singing: Mutex<bool>,
    pub paths: AppPaths,
    /// Its data folder, where there is one.
    pub ultrastar_dj: Option<PathBuf>,
    /// A backup took the place of the settings at this start.
    pub restored: bool,
    pub engine: EngineControl,
    /// One scan the host asked for at a time; true stops it.
    pub scanning: AtomicBool,
    pub stop_scan: AtomicBool,
    /// The app ends.
    pub closing: AtomicBool,
    /// The page has work to save before the window closes.
    pub unsaved_work: AtomicBool,
    document: Mutex<AppDocument>,
    marks: Mutex<SongMarks>,
    view: Mutex<LibraryView>,
}

/// The songs or the sources are other ones, or can be used again, or cannot.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct LibraryChanged;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
pub enum NoticeKind {
    Info,
    Success,
    Warning,
}

/// Something to tell the host, in the interface's language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub kind: NoticeKind,
    pub title: Said,
    pub detail: Said,
    /// It changes the singing right now: shown also while a song runs. All else waits (docs/ui, rule 2).
    pub during_song: bool,
}

/// A warning with a button that opens Audio Input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
pub struct NotCalibrated {
    pub title: Said,
    pub detail: Said,
}

/// The settings the interface knows so far. The document has more; they stay as they are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub light_theme: bool,
    pub tooltips: bool,
    pub columns: Vec<Column>,
    pub show_broken: bool,
    pub show_blacklisted: bool,
    pub note_bar_style: NoteBarStyle,
    /// Faint lines behind the notes.
    pub grid_lines: bool,
    pub reduce_effects: bool,
}

impl Settings {
    fn of(document: &AppDocument) -> Self {
        Self {
            light_theme: document.light_theme,
            tooltips: !document.hide_tooltips,
            columns: document.columns().into_iter().map(Column::of).collect(),
            show_broken: document.show_broken_songs,
            show_blacklisted: !document.hide_blacklisted_songs,
            note_bar_style: document.note_bar_style.into(),
            grid_lines: !document.hide_grid_lines,
            reduce_effects: document.reduce_effects,
        }
    }

    fn write_to(&self, document: &mut AppDocument) {
        document.light_theme = self.light_theme;
        document.hide_tooltips = !self.tooltips;
        document.set_columns(&self.columns.iter().filter_map(|c| c.optional()).collect::<Vec<_>>());
        document.show_broken_songs = self.show_broken;
        document.hide_blacklisted_songs = !self.show_blacklisted;
        document.note_bar_style = self.note_bar_style.into();
        document.hide_grid_lines = !self.grid_lines;
        document.reduce_effects = self.reduce_effects;
    }
}

/// What the host marked on one song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub song_id: String,
    pub favourite: bool,
    pub broken: bool,
    pub blacklisted: bool,
    pub note: String,
}

impl From<&SongMark> for Mark {
    fn from(mark: &SongMark) -> Self {
        Self {
            song_id: mark.song_id.clone(),
            favourite: mark.favourite,
            broken: mark.broken,
            blacklisted: mark.blacklisted,
            note: mark.note.clone().unwrap_or_default(),
        }
    }
}

impl Desktop {
    pub fn open(
        app: &AppHandle,
        paths: AppPaths,
        engine: EngineControl,
        site: Site,
        ultrastar_dj: Option<PathBuf>,
    ) -> Result<Self, StoreError> {
        let Start { is_first, has_restored } = prepare_settings(&paths.settings, ultrastar_dj.as_deref());
        // Taking over Ultrastar DJ's settings goes the same way
        let is_backup = std::fs::remove_file(paths.cache.join(TAKEN_OVER)).is_err();
        let store = JsonSettingsStore::new(&paths.settings);
        let database = Arc::new(Database::open(&paths.library_database())?);
        let catalog: Arc<dyn UsdbCatalog> = Arc::new(SqliteUsdbCatalog::new(database.clone()));
        let library = Library::open(
            store.clone(),
            SqliteSongRepository::new(database.clone()),
            catalog.clone(),
            LibraryTiming::default(),
            Box::new({
                let app = app.clone();
                move |event| on_library_event(&app, event)
            }),
        )?;
        let usdb = Arc::new(Usdb::open(app, site, store.clone(), catalog, paths.cache.join("usdb"))?);
        let books = Books::open(&database, ultrastar_dj.as_deref().filter(|_| is_first))?;
        let party = open_party(&store, &library.songs(), books.history.last_evening());
        let marks = SongMarks::new(MarksDocument::load(&store).marks);
        usdb.set_favourites(marks.favourite_ids().iter().map(String::as_str));
        Ok(Self {
            usdb,
            books,
            failures: Failures::open(SqliteLoadFailureStore::new(database)),
            party: Mutex::new(party),
            tv_controls: Mutex::default(),
            told_singers: Mutex::default(),
            named_lanes: Mutex::default(),
            told_singing: Mutex::new(false),
            paths,
            ultrastar_dj,
            restored: has_restored && is_backup,
            document: Mutex::new(AppDocument::load(&store)),
            marks: Mutex::new(marks),
            view: Mutex::default(),
            scanning: AtomicBool::new(false),
            stop_scan: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            unsaved_work: AtomicBool::new(false),
            store,
            library,
            engine,
        })
    }

    /// Finds what changed in the song folders while the app was closed. One without songs yet is being read already.
    pub fn catch_up(&self) {
        for source in self.library.sources().into_iter().filter(|s| {
            s.enabled && self.library.is_available(&s.id) && self.library.count_for(&s.id).is_ok_and(|songs| songs > 0)
        }) {
            if let Err(e) = self.library.rescan(&source.id, |_| {}, &self.closing)
                && !self.closing.load(Ordering::Relaxed)
            {
                log::warn!("{} could not be read again: {e}", source.label);
            }
        }
    }

    pub fn document(&self) -> AppDocument {
        lock(&self.document).clone()
    }

    /// Saves the changed settings; if that fails, nothing has changed.
    pub fn change_document(&self, change: impl FnOnce(&mut AppDocument)) -> Result<(), StoreError> {
        let mut document = lock(&self.document);
        let mut changed = document.clone();
        change(&mut changed);
        if changed != *document {
            changed.save(&self.store)?;
            *document = changed;
        }
        Ok(())
    }

    pub fn settings(&self) -> Settings {
        Settings::of(&lock(&self.document))
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StoreError> {
        self.change_document(|document| settings.write_to(document))
    }

    pub fn rows(&self) -> SongRows {
        self.view().rows()
    }

    pub fn query(&self, query: LibraryQuery) -> QueryResult {
        let settings = self.settings();
        let mut view = self.view();
        let marks = lock(&self.marks);
        let rules = MarkRules { marks: &marks, show_broken: settings.show_broken, show_blacklisted: settings.show_blacklisted };
        let numbers =
            Numbers { plays: self.books.history.play_counts(&self.library.songs()), ratings: self.books.ratings.summaries() };
        view.query(query, &rules, numbers, |id| self.library.source_label(id))
    }

    fn view(&self) -> MutexGuard<'_, LibraryView> {
        let mut view = lock(&self.view);
        view.update(self.library.songs());
        view
    }

    pub fn song(&self, id: &str) -> Option<Song> {
        self.library.songs().iter().find(|song| song.id == id).cloned()
    }

    pub fn marks(&self) -> Vec<Mark> {
        lock(&self.marks).all().map(Mark::from).collect()
    }

    pub fn set_mark(&self, mark: &Mark) -> Result<(), StoreError> {
        let song = self.song(&mark.song_id).ok_or("this song is no longer in the library")?;
        let mut marks = lock(&self.marks);
        let mut changed = marks.clone();
        changed.set(&song, |m| {
            m.favourite = mark.favourite;
            m.broken = mark.broken;
            m.blacklisted = mark.blacklisted;
            m.note = Some(mark.note.trim().to_owned()).filter(|note| !note.is_empty());
        });
        self.save_marks(&changed)?;
        self.usdb.set_favourites(changed.favourite_ids().iter().map(String::as_str));
        *marks = changed;
        Ok(())
    }

    pub fn is_blacklisted(&self, song_id: &str) -> bool {
        lock(&self.marks).blacklisted_ids().contains(song_id)
    }

    /// A song whose folder was moved keeps its mark.
    fn reattach_marks(&self) {
        let songs = self.library.songs();
        let mut marks = lock(&self.marks);
        if marks.reattach(&songs)
            && let Err(e) = self.save_marks(&marks)
        {
            log::warn!("The moved marks could not be saved: {e}");
        }
    }

    fn save_marks(&self, marks: &SongMarks) -> Result<(), StoreError> {
        MarksDocument { marks: marks.all().cloned().collect() }.save(&self.store)
    }
}

/// In the cache folder: what waits for the next start are Ultrastar DJ's settings, no backup.
pub const TAKEN_OVER: &str = "taken-over";

struct Start {
    is_first: bool,
    has_restored: bool,
}

/// Before anything reads the settings: a backup the host chose to restore comes first, and the first start of all takes over
/// what Ultrastar DJ has. Neither may keep the app from starting.
fn prepare_settings(folder: &Path, ultrastar_dj: Option<&Path>) -> Start {
    let restored = settings_backup::apply_pending(folder);
    match &restored {
        Ok(0) => {}
        Ok(count) => log::info!("{count} settings documents restored from a backup"),
        Err(e) => log::warn!("The backup could not be restored: {e}"),
    }
    let is_first = std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none());
    if let Some(dj) = ultrastar_dj.filter(|_| is_first) {
        match import_ultrastar_dj(dj, folder) {
            Ok(import) => log::info!("From Ultrastar DJ: {:?}, unreadable: {:?}", import.imported, import.unreadable),
            Err(e) => log::warn!("Ultrastar DJ's settings could not be taken over: {e}"),
        }
    }
    Start { is_first, has_restored: restored.is_ok_and(|count| count > 0) }
}

/// Waits for whoever has it; a panic elsewhere must not end the party.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn on_library_event(app: &AppHandle, event: LibraryEvent) {
    let notice = match event {
        LibraryEvent::Changed | LibraryEvent::ChartsChanged(_) => {
            if let Some(desktop) = app.try_state::<Desktop>() {
                desktop.reattach_marks();
                desktop.books.ratings.library_changed(&desktop.library.songs());
                desktop.refresh_party(app);
            }
            library_changed(app);
            return;
        }
        LibraryEvent::AvailabilityChanged => {
            if let Some(desktop) = app.try_state::<Desktop>() {
                desktop.refresh_party(app);
            }
            library_changed(app);
            return;
        }
        LibraryEvent::WatchFailed { label } => Notice {
            kind: NoticeKind::Warning,
            during_song: false,
            title: Said::format("drive.watch_failed", "Changes are not followed: {0}", &[label.into()]),
            detail: {
                let english = "New and changed songs in this folder show up after a Rescan in Song Sources.";
                Said::get("drive.watch_failed_detail", english)
            },
        },
        LibraryEvent::SourceMissing { label, songs, at_start } => Notice {
            kind: NoticeKind::Warning,
            during_song: false,
            title: if at_start {
                Said::format("drive.not_connected", "Not connected: {0}", &[label.into()])
            } else {
                Said::format("drive.removed", "Drive removed: {0}", &[label.into()])
            },
            detail: if at_start {
                let english = "Its {0} songs are greyed out until the drive is connected.";
                Said::format("drive.not_connected_detail", english, &[songs.into()])
            } else {
                Said::format("drive.removed_detail", "Its {0} songs are greyed out until it is back.", &[songs.into()])
            },
        },
        LibraryEvent::SourceReturned { label, songs, rescanned } => Notice {
            kind: NoticeKind::Success,
            during_song: false,
            title: Said::format("drive.connected", "Drive connected: {0}", &[label.into()]),
            detail: if rescanned {
                Said::format("drive.connected_detail", "{0} songs available again.", &[songs.into()])
            } else {
                let english = "Its songs are available again (the rescan failed — use Rescan in Song Sources).";
                Said::get("drive.connected_rescan_failed", english)
            },
        },
    };
    send(app, notice);
}

fn library_changed(app: &AppHandle) {
    send(app, LibraryChanged);
    songbook::library_changed(app);
    if let Ok(sound) = sound(app) {
        sound.music.library_changed();
    }
}

pub fn send_notice(app: &AppHandle, uk_app::Notice { kind, title, detail, action, during_song }: uk_app::Notice) {
    let kind = match kind {
        uk_app::NoticeKind::Info => NoticeKind::Info,
        uk_app::NoticeKind::Warning => NoticeKind::Warning,
    };
    match action {
        Some(uk_app::NoticeAction::Calibrate) => send(app, NotCalibrated { title, detail }),
        None => send(app, Notice { kind, title, detail, during_song }),
    }
}

pub fn send(app: &AppHandle, event: impl Event + Clone + Serialize) {
    if let Err(e) = event.emit(app) {
        log::warn!("An event did not reach the page: {e}");
    }
}

/// Set back when the scan ends, however it ends.
pub struct ScanGuard<'a>(&'a Desktop);

impl<'a> ScanGuard<'a> {
    pub fn begin(desktop: &'a Desktop) -> Option<Self> {
        (!desktop.scanning.swap(true, Ordering::Relaxed)).then(|| {
            desktop.stop_scan.store(false, Ordering::Relaxed);
            Self(desktop)
        })
    }
}

impl Drop for ScanGuard<'_> {
    fn drop(&mut self) {
        self.0.scanning.store(false, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_store::documents::LibraryColumn;

    #[test]
    fn the_first_start_takes_over_ultrastar_djs_settings() {
        let (dj, ours) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::create_dir(dj.path().join("settings")).unwrap();
        std::fs::write(dj.path().join("settings/app.json"), r#"{"language": "pl"}"#).unwrap();
        let language = || AppDocument::load(&JsonSettingsStore::new(ours.path())).language;

        prepare_settings(ours.path(), Some(dj.path()));
        assert_eq!(language().as_deref(), Some("pl"));
        std::fs::write(ours.path().join("app.json"), r#"{"language": "de"}"#).unwrap();
        prepare_settings(ours.path(), Some(dj.path()));
        assert_eq!(language().as_deref(), Some("de"), "only once");
    }

    #[test]
    fn settings_leave_the_rest_of_the_document_alone() {
        let mut document = AppDocument { language: Some("pl".into()), reduce_effects: true, ..AppDocument::first_start() };
        let mut settings = Settings::of(&document);
        assert!(settings.light_theme && settings.tooltips && settings.show_broken && settings.show_blacklisted);
        // Plays and the three of the ratings are kept apart from the others
        assert_eq!(settings.columns.len(), LibraryColumn::DEFAULT_VISIBLE.len() + 4);
        assert!(
            [Column::Plays, Column::Ratings, Column::Liked, Column::Accuracy]
                .iter()
                .all(|column| settings.columns.contains(column))
        );

        settings.light_theme = false;
        settings.columns = vec![Column::Artist, Column::Tags, Column::Bpm];
        settings.write_to(&mut document);
        assert_eq!((document.language.as_deref(), document.reduce_effects), (Some("pl"), true));
        assert_eq!(document.visible_columns, Some(vec![LibraryColumn::Artist, LibraryColumn::Bpm]));
        assert!(document.show_tags_column && !document.light_theme);
        assert_eq!(Settings::of(&document).columns, [Column::Artist, Column::Tags, Column::Bpm]);
    }
}
