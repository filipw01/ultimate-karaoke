//! The C# tests of `UsdbTests.cs` (its two about the stored catalog are in `uk-store`) and those of what had none there.
//!
//! No test asks the real site: pages come from [`fake_site`] on this computer or from [`fake_client`].

mod client_tests;
mod fake_client;
mod fake_site;
mod html_tests;
mod service_tests;
mod status_tests;
mod text_downloader_tests;
mod text_store_tests;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tempfile::TempDir;
use uk_core::songs::{UsdbCatalog, UsdbCatalogEntry};
use uk_store::{Database, JsonSettingsStore, SqliteUsdbCatalog};
use uk_usdb::UsdbTextStore;

/// The app's data in a temporary folder.
struct Data {
    dir: TempDir,
    catalog: Arc<dyn UsdbCatalog>,
}

impl Data {
    fn new() -> Self {
        let dir = tempfile::Builder::new().prefix("uk-usdb-").tempdir().unwrap();
        let database = Arc::new(Database::open(&dir.path().join("library.db")).unwrap());
        Self { dir, catalog: Arc::new(SqliteUsdbCatalog::new(database)) }
    }

    fn with(entries: &[UsdbCatalogEntry]) -> Self {
        let data = Self::new();
        data.catalog.upsert(entries).unwrap();
        data
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn settings(&self) -> JsonSettingsStore {
        JsonSettingsStore::new(self.path())
    }

    fn texts_folder(&self) -> PathBuf {
        self.path().join("cache/usdb")
    }

    fn texts(&self) -> UsdbTextStore {
        UsdbTextStore::new(self.settings(), self.texts_folder(), self.catalog.clone())
    }
}

fn entry(id: i32, usdb_mtime: i64) -> UsdbCatalogEntry {
    UsdbCatalogEntry {
        song_id: id,
        artist: "Artist".into(),
        title: format!("Title {id}"),
        usdb_mtime,
        ..UsdbCatalogEntry::default()
    }
}
