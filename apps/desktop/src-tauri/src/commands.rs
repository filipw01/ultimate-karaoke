//! What the page can ask for. Everything that reads disks or waits runs away from the window's thread.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tauri_specta::Event;
use uk_core::songs::{StoreError, UsdbCatalogEntry};
use uk_core::updates::release_note_lines;
use uk_store::ScanProgress;

use crate::desktop::{Desktop, Mark, ScanGuard, Settings, send};
use crate::details::{self, SongDetails};
use crate::engine::EngineStatus;
use crate::library_view::{LibraryQuery, QueryResult, SongRows};
use crate::songbook;
use crate::sound::sound;
use crate::texts::{self, Language, Texts};

/// Between two progress messages of a scan.
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

pub type Answer<T> = Result<T, String>;

/// Runs `work` away from the window's thread.
pub async fn away<T: Send + 'static>(app: AppHandle, work: impl FnOnce(&AppHandle, &Desktop) -> T + Send + 'static) -> Answer<T> {
    let work = move || work(&app, &app.state::<Desktop>());
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())
}

pub fn told<T>(result: Result<T, StoreError>) -> Answer<T> {
    result.map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct AppInfo {
    pub version: String,
    /// Built from a checkout, not a release.
    pub development: bool,
    pub can_update: bool,
    pub languages: Vec<Language>,
    /// False until the host chose one: the page then uses the system's.
    pub language_chosen: bool,
    pub settings: Settings,
    /// A backup took the place of the settings at this start.
    pub restored: bool,
    /// What the computer has, if it says so.
    pub memory_gb: Option<f64>,
    /// The self-check runs (`--check`): the part it goes through.
    pub check: Option<String>,
}

#[tauri::command]
pub fn app_info(desktop: State<Desktop>, check: State<crate::check::Check>) -> AppInfo {
    let release = crate::updates::installed();
    AppInfo {
        can_update: release.is_some() && !check.is_on(),
        version: crate::updates::version(),
        development: release.is_none(),
        languages: texts::languages(),
        language_chosen: desktop.document().language.is_some(),
        settings: desktop.settings(),
        restored: desktop.restored,
        memory_gb: memory_gb(),
        check: check.is_on().then(|| check.part.clone().unwrap_or_else(|| "library".into())),
    }
}

/// What this version brought, from CHANGELOG.md or its Polish copy.
#[tauri::command]
pub fn whats_new(language: String) -> Vec<String> {
    let changelog = if language == "pl" { include_str!("../../CHANGELOG.pl.md") } else { include_str!("../../CHANGELOG.md") };
    notes_of(changelog, env!("CARGO_PKG_VERSION"))
}

/// The part under `## <version>`, up to the next version.
fn notes_of(changelog: &str, version: &str) -> Vec<String> {
    let mut versions = changelog.split("\n## ").skip(1);
    let notes = versions.find_map(|part| part.split_once('\n').filter(|(title, _)| title.split(' ').next() == Some(version)));
    notes.map(|(_, notes)| release_note_lines(notes)).unwrap_or_default()
}

/// `--memory-gb <n>`: as if it was another computer, for a check.
fn memory_gb() -> Option<f64> {
    static TOTAL: LazyLock<Option<f64>> = LazyLock::new(|| {
        let memory = sysinfo::RefreshKind::nothing().with_memory(sysinfo::MemoryRefreshKind::nothing().with_ram());
        crate::option("--memory-gb")
            .and_then(|n| n.to_str()?.parse().ok())
            .or_else(|| Some(sysinfo::System::new_with_specifics(memory).ok()?.total_memory() as f64 / f64::from(1 << 30)))
    });
    *TOTAL
}

/// The texts of the chosen language, or of the system's. From here on messages from below speak it as well.
#[tauri::command]
pub fn app_texts(desktop: State<Desktop>, system_language: String) -> Texts {
    let texts = texts::table(texts::pick(desktop.document().language.as_deref(), &system_language));
    texts::speak(&texts);
    texts
}

#[tauri::command]
pub fn choose_language(desktop: State<Desktop>, code: String) -> Answer<Texts> {
    let texts = texts::table(texts::pick(Some(&code), ""));
    told(desktop.change_document(|document| document.language = Some(texts.language.clone())))?;
    texts::speak(&texts);
    Ok(texts)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, desktop: State<Desktop>, settings: Settings) -> Answer<()> {
    told(desktop.save_settings(&settings))?;
    if let Ok(sound) = sound(&app) {
        let document = desktop.document();
        sound.show.stage.set_settings(document.screen_settings());
    }
    Ok(())
}

// --- Library ---

#[tauri::command]
pub async fn songs(app: AppHandle) -> Answer<SongRows> {
    away(app, |_, desktop| desktop.rows()).await
}

#[tauri::command]
pub async fn query_songs(app: AppHandle, query: LibraryQuery) -> Answer<QueryResult> {
    away(app, |_, desktop| desktop.query(query)).await
}

#[tauri::command]
pub fn marks(desktop: State<Desktop>) -> Vec<Mark> {
    desktop.marks()
}

#[tauri::command]
pub async fn set_mark(app: AppHandle, mark: Mark) -> Answer<()> {
    away(app, move |app, desktop| {
        told(desktop.set_mark(&mark))?;
        songbook::marks_changed(app);
        Ok(())
    })
    .await?
}

#[tauri::command]
pub async fn song_details(app: AppHandle, song_id: String) -> Answer<Option<SongDetails>> {
    away(app, move |_, desktop| desktop.song(&song_id).map(|song| details::of(&song, &desktop.usdb))).await
}

/// Selects the song's chart in the file manager.
#[tauri::command]
pub async fn show_song_in_folder(app: AppHandle, song_id: String) -> Answer<()> {
    away(app, move |app, desktop| {
        let path = desktop.song(&song_id).and_then(|song| song.txt_path).ok_or("this song has no file")?;
        app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
    })
    .await?
}

/// Opens the song's YouTube page in the browser.
#[tauri::command]
pub async fn open_song_on_youtube(app: AppHandle, song_id: String) -> Answer<()> {
    away(app, move |app, desktop| {
        let id = desktop.song(&song_id).and_then(|song| song.youtube_id).ok_or("this song has no video on YouTube")?;
        app.opener().open_url(format!("https://www.youtube.com/watch?v={id}"), None::<&str>).map_err(|e| e.to_string())
    })
    .await?
}

/// Opens a page in the browser; nothing but a page.
#[tauri::command]
pub async fn open_link(app: AppHandle, url: String) -> Answer<()> {
    away(app, move |app, _| {
        if !url.starts_with("https://") {
            return Err(format!("{url} is no web page"));
        }
        app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
    })
    .await?
}

/// Shows a folder in the file manager.
#[tauri::command]
pub async fn open_folder(app: AppHandle, path: String) -> Answer<()> {
    away(app, move |app, _| {
        if !Path::new(&path).is_dir() {
            return Err(format!("{path} is no folder"));
        }
        app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
    })
    .await?
}

// --- Song sources ---

#[derive(Debug, Clone, Serialize, Type)]
pub struct SongSource {
    pub id: String,
    pub label: String,
    /// None: not a folder (USDB).
    pub path: Option<String>,
    pub enabled: bool,
    /// Its folder is there.
    pub available: bool,
    /// Songs in the library, also while it is off.
    pub songs: u32,
}

#[tauri::command]
pub async fn sources(app: AppHandle) -> Answer<Vec<SongSource>> {
    away(app, |_, desktop| {
        let library = &desktop.library;
        let source = |source: uk_core::songs::SongSource| SongSource {
            available: library.is_available(&source.id),
            songs: library.count_for(&source.id).unwrap_or_default() as u32,
            id: source.id,
            label: source.label,
            path: source.path,
            enabled: source.enabled,
        };
        let folders = library.sources().into_iter().map(source);
        // USDB is one more, once it has songs
        let count = desktop.library.usdb_count();
        let usdb = (count > 0).then(|| SongSource {
            available: library.is_available(UsdbCatalogEntry::SOURCE_ID),
            songs: count as u32,
            id: UsdbCatalogEntry::SOURCE_ID.into(),
            label: library.source_label(UsdbCatalogEntry::SOURCE_ID),
            path: None,
            enabled: true,
        });
        folders.chain(usdb).collect()
    })
    .await
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct Scanning {
    pub songs: u32,
    pub files: u32,
    pub done: bool,
}

/// Asks for a folder and reads its songs. False: the host chose none.
#[tauri::command]
pub async fn add_source(app: AppHandle, title: String) -> Answer<bool> {
    away(app, move |app, desktop| {
        let window = app.get_webview_window("main").ok_or("no window")?;
        let Some(folder) = app.dialog().file().set_title(title).set_parent(&window).blocking_pick_folder() else {
            return Ok(false);
        };
        let folder = folder.into_path().map_err(|e| e.to_string())?;
        add_folder(app, desktop, &folder).map(|()| true)
    })
    .await?
}

pub fn add_folder(app: &AppHandle, desktop: &Desktop, folder: &Path) -> Answer<()> {
    scan(app, desktop, |on_progress| desktop.library.add_local_folder(folder, on_progress, &desktop.stop_scan))
}

#[tauri::command]
pub async fn rescan_source(app: AppHandle, source_id: String) -> Answer<()> {
    away(app, move |app, desktop| {
        scan(app, desktop, |on_progress| desktop.library.rescan(&source_id, on_progress, &desktop.stop_scan))
    })
    .await?
}

fn scan(
    app: &AppHandle,
    desktop: &Desktop,
    work: impl FnOnce(&mut dyn FnMut(ScanProgress)) -> Result<(), StoreError>,
) -> Answer<()> {
    let Some(_scanning) = ScanGuard::begin(desktop) else { return Err("a scan is running already".into()) };
    let (mut last, mut told_at) = (Scanning { songs: 0, files: 0, done: false }, Instant::now());
    send(app, last.clone());
    let result = work(&mut |progress: ScanProgress| {
        last = Scanning { songs: progress.parsed as u32, files: progress.found as u32, done: false };
        if told_at.elapsed() >= PROGRESS_EVERY {
            told_at = Instant::now();
            send(app, last.clone());
        }
    });
    send(app, Scanning { done: true, ..last });
    told(result)
}

#[tauri::command]
pub async fn set_source_enabled(app: AppHandle, source_id: String, enabled: bool) -> Answer<()> {
    away(app, move |_, desktop| told(desktop.library.set_enabled(&source_id, enabled))).await?
}

/// Takes the folder out of the library. The songs on disk stay.
#[tauri::command]
pub async fn remove_source(app: AppHandle, source_id: String) -> Answer<()> {
    away(app, move |_, desktop| told(desktop.library.remove_source(&source_id))).await?
}

#[tauri::command]
pub async fn open_source_folder(app: AppHandle, source_id: String) -> Answer<()> {
    away(app, move |app, desktop| {
        let path = desktop.library.sources().into_iter().find(|source| source.id == source_id).and_then(|source| source.path);
        open(app, path.ok_or("this source is not a folder")?.into())
    })
    .await?
}

pub fn open(app: &AppHandle, path: PathBuf) -> Answer<()> {
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

// --- Engine ---

#[tauri::command]
pub fn engine_status(desktop: State<Desktop>) -> EngineStatus {
    desktop.engine.status()
}

/// Returns when the engine answers or has failed; [`crate::engine::EngineChanged`] tells the rest.
#[tauri::command]
pub async fn start_engine(app: AppHandle) -> Answer<()> {
    away(app, |app, desktop| desktop.engine.start(app)).await
}

#[tauri::command]
pub async fn stop_engine(app: AppHandle) -> Answer<()> {
    away(app, |app, desktop| desktop.engine.stop(app)).await
}

/// While the page is in the Creator, the engine is not stopped for being idle. Not `async`: it counts before the start that
/// follows.
#[tauri::command]
pub fn set_engine_in_use(desktop: State<Desktop>, on: bool) {
    desktop.engine.set_in_use(on);
}

#[tauri::command]
pub async fn open_engine_log(app: AppHandle) -> Answer<()> {
    away(app, |app, desktop| open(app, desktop.engine.log_path().filter(|path| path.exists()).ok_or("there is no log yet")?))
        .await?
}

pub fn stop_everything(app: &AppHandle) {
    if let Some(desktop) = app.try_state::<Desktop>() {
        desktop.closing.store(true, Ordering::Relaxed);
        desktop.stop_scan.store(true, Ordering::Relaxed);
        desktop.engine.stop_with_app();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_has_the_notes_of_this_version_only() {
        let changelog = "# What's new\n\nFor people.\n\n## 0.2.0 (soon)\n\n- **New**\n\n## 0.1.0\n\n- First\n- Second\n";
        assert_eq!(notes_of(changelog, "0.2.0"), ["New"]);
        assert_eq!(notes_of(changelog, "0.1.0"), ["First", "Second"]);
        assert!(notes_of(changelog, "0.1").is_empty());
        let [english, polish] = ["en", "pl"].map(|language| whats_new(language.into()));
        assert!(!english.is_empty(), "CHANGELOG.md has a part for this version");
        assert_eq!(english.len(), polish.len(), "and so has CHANGELOG.pl.md");
        assert_ne!(english, polish);
    }
}
