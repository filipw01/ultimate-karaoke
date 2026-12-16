use std::error::Error;

use serde::{Deserialize, Serialize};

use super::{LoadFailure, Song};

/// A place songs come from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongSource {
    pub id: String,
    #[serde(rename = "type")]
    pub source_type: SongSourceType,
    pub label: String,
    /// Set for local folders.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SongSourceType {
    LocalFolder,
    Usdb,
}

fn enabled_by_default() -> bool {
    true
}

impl SongSource {
    /// A folder, labelled with its name. `id` is a new unique id.
    pub fn local_folder(id: impl Into<String>, path: impl Into<String>) -> Self {
        let path = path.into();
        let label = file_name(path.trim_end_matches(['/', '\\'])).to_owned();
        Self { id: id.into(), source_type: SongSourceType::LocalFolder, label, path: Some(path), enabled: true }
    }
}

/// The last part of a path.
pub(super) fn file_name(path: &str) -> &str {
    path.rsplit(std::path::is_separator).next().unwrap_or(path)
}

/// Why a store could not read or write.
pub type StoreError = Box<dyn Error + Send + Sync>;

/// Library persistence. Implementations are safe to call from any thread; queries return snapshots.
pub trait SongRepository: Send + Sync {
    /// Replaces every song of `source_id` with `songs` in one transaction.
    fn replace_source(&self, source_id: &str, songs: &[Song]) -> Result<(), StoreError>;
    fn remove_source(&self, source_id: &str) -> Result<(), StoreError>;
    fn all(&self) -> Result<Vec<Song>, StoreError>;
    fn count_by_source(&self, source_id: &str) -> Result<usize, StoreError>;

    /// Upgraded from an older library: local songs lack what only a scan finds (duets) — rescan them once.
    fn needs_rescan(&self) -> bool;
}

/// Persists [`LoadFailure`]s (in the library database, so they survive restarts and rescans).
pub trait LoadFailureStore: Send + Sync {
    fn all(&self) -> Result<Vec<LoadFailure>, StoreError>;
    fn save(&self, failure: &LoadFailure) -> Result<(), StoreError>;
    fn remove(&self, song_id: &str) -> Result<(), StoreError>;
}
