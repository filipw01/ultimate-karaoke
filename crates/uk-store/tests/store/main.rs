//! The C# tests of `UltrastarDJ.Infrastructure.Tests` that are about storage, one module per file, and the tests of what
//! is new here. Everything happens in temporary folders; `real_library_tests` and `real_dj_data_tests` also read
//! `$ULTRASTAR_SONGS` and `$DJ_DATA`.

mod app_paths_tests;
mod chart_file_tests;
mod database_tests;
mod dj_history_import_tests;
mod dj_import_tests;
mod documents_tests;
mod folder_scanner_tests;
mod json_settings_store_tests;
mod library_tests;
mod real_dj_data_tests;
mod real_library_tests;
mod settings_backup_tests;
mod sidecar_locator_tests;
mod sqlite_load_failure_store_tests;
mod sqlite_singing_history_store_tests;
mod sqlite_song_rating_store_tests;
mod sqlite_song_repository_tests;
mod sqlite_usdb_catalog_tests;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tempfile::TempDir;
use uk_core::songs::Song;
use uk_store::Database;

fn temp_dir() -> TempDir {
    tempfile::Builder::new().prefix("uk-store-").tempdir().unwrap()
}

fn open(path: &Path) -> Arc<Database> {
    Arc::new(Database::open(path).unwrap())
}

/// Writes a file and the folders it needs.
fn write(path: impl Into<PathBuf>, content: impl AsRef<[u8]>) -> PathBuf {
    let path = path.into();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, content).unwrap();
    path
}

fn chart(artist: &str, title: &str) -> String {
    format!("#TITLE:{title}\n#ARTIST:{artist}\n#BPM:300\n#GAP:1000\n#MP3:a.mp3\n: 0 1 0 la\nE\n")
}

fn titles(songs: &[Song]) -> Vec<&str> {
    songs.iter().map(|song| song.title.as_str()).collect()
}
