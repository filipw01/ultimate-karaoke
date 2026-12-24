use std::collections::HashSet;
use std::fmt;

use super::{Song, StoreError};
use crate::localization::Said;
use serde::{Deserialize, Serialize};

/// One row of the USDB song list. Notes and YouTube id live in the song txt, fetched on load.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsdbCatalogEntry {
    pub song_id: i32,
    pub artist: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<String>,
    #[serde(default)]
    pub golden_notes: bool,
    #[serde(default)]
    pub rating: f64,
    #[serde(default)]
    pub views: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    /// USDB "lastchange" unix timestamp; drives incremental sync.
    #[serde(default)]
    pub usdb_mtime: i64,
}

impl UsdbCatalogEntry {
    pub const SOURCE_ID: &str = "usdb";

    /// Library view of this entry. [`Song::bpm`] is unknown (0) until the txt has been fetched.
    pub fn to_song(&self) -> Song {
        Song {
            id: format!("{}::{}", Self::SOURCE_ID, self.song_id),
            source_id: Self::SOURCE_ID.to_owned(),
            usdb_id: Some(self.song_id),
            title: self.title.clone(),
            artist: self.artist.clone(),
            // USDB marks duets in the title — known from the list, before the txt is fetched.
            is_duet: self.title.to_ascii_uppercase().contains("[DUET]"),
            bpm: 0.0,
            year: self.year,
            language: self.language.clone(),
            genre: self.genre.clone(),
            edition: self.edition.clone(),
            creator: self.creator.clone(),
            usdb_views: Some(self.views),
            usdb_mtime: Some(self.usdb_mtime),
            ..Song::default()
        }
    }
}

/// Progress of a catalog sync: rows fetched so far (the total is unknown — USDB pages until a short page).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsdbSyncProgress {
    pub fetched: usize,
}

/// USDB rejected or failed a request (network, not logged in, song deleted).
#[derive(Debug)]
pub struct UsdbError {
    pub message: Said,
    pub source: Option<StoreError>,
}

impl fmt::Display for UsdbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for UsdbError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source.as_deref().map(|e| e as _)
    }
}

/// usdb.animux.de over HTTP. Stateful: [`login`](Self::login) establishes the session. Dropping a future cancels it.
pub trait UsdbClient: Send + Sync {
    fn is_logged_in(&self) -> bool;

    /// False on wrong credentials; an error on network failure.
    fn login(&self, username: &str, password: &str) -> impl Future<Output = Result<bool, UsdbError>> + Send;

    /// Forgets the session; the next request needs [`login`](Self::login) again.
    fn logout(&self);

    /// Every song, oldest id first, one page (≤ 100 rows) at a time so callers can persist as they go; an error of
    /// `on_page` ends it. Slow (~270 pages).
    fn fetch_all_pages(
        &self,
        on_page: impl FnMut(Vec<UsdbCatalogEntry>) -> Result<(), UsdbError> + Send,
    ) -> impl Future<Output = Result<(), UsdbError>> + Send;

    /// Songs changed after the watermark, newest first; stops at the first already-known row.
    fn fetch_updated(
        &self,
        watermark: &UsdbWatermark,
        on_progress: impl FnMut(UsdbSyncProgress) + Send,
    ) -> impl Future<Output = Result<Vec<UsdbCatalogEntry>, UsdbError>> + Send;

    /// Raw UltraStar txt of a song.
    fn song_txt(&self, song_id: i32) -> impl Future<Output = Result<String, UsdbError>> + Send;
}

/// The newest [`UsdbCatalogEntry::usdb_mtime`] and the ids sharing it (0 and empty when the catalog is empty).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsdbWatermark {
    pub last_mtime: i64,
    pub ids: HashSet<i32>,
}

/// Local copy of the USDB song list.
pub trait UsdbCatalog: Send + Sync {
    fn count(&self) -> Result<usize, StoreError>;
    fn all(&self) -> Result<Vec<UsdbCatalogEntry>, StoreError>;
    /// Insert or update; existing rows with the same id are replaced.
    fn upsert(&self, entries: &[UsdbCatalogEntry]) -> Result<(), StoreError>;
    fn clear(&self) -> Result<(), StoreError>;
    fn watermark(&self) -> Result<UsdbWatermark, StoreError>;
}
