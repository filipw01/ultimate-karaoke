//! What Ultimate Karaoke keeps on disk, ported from Ultrastar DJ's `UltrastarDJ.Infrastructure` and its `LibraryService`
//! (see `PORTING.md` in `uk-core`): the library database, the song folders and what changes in them, the settings
//! documents with backup and import, and where the sidecar programs are.
//!
//! Functions block; the app calls them away from its interface thread. [`Library`] has threads of its own and reports
//! through its callback.

mod app_paths;
mod chart_file;
mod database;
mod dj_history_import;
mod dj_import;
pub mod documents;
mod folder_scanner;
mod folder_watcher;
mod library;
mod load_failure_store;
mod rating_store;
pub mod settings_backup;
mod settings_store;
mod sidecar_locator;
mod singing_history_store;
mod song_repository;
mod usdb_catalog;

pub use app_paths::AppPaths;
pub use chart_file::{DiskFiles, last_write_utc, parse_chart, read_chart, with_notes};
pub use database::Database;
pub use dj_history_import::{DjHistory, import_ultrastar_dj_history};
pub use dj_import::{DjImport, import_ultrastar_dj};
pub use folder_scanner::{ScanError, ScanProgress, scan_folder};
pub use folder_watcher::BurstTiming;
pub use library::{Library, LibraryEvent, LibraryTiming, OnLibraryEvent};
pub use load_failure_store::SqliteLoadFailureStore;
pub use rating_store::SqliteSongRatingStore;
pub use settings_store::JsonSettingsStore;
pub use sidecar_locator::SidecarLocator;
pub use singing_history_store::SqliteSingingHistoryStore;
pub use song_repository::{ChartChanges, SqliteSongRepository};
pub use usdb_catalog::SqliteUsdbCatalog;
