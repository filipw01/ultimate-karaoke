use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use flate2::Compression;
use flate2::write::GzEncoder;
use serde::Serialize;
use tokio::sync::Mutex;
use uk_core::songbook::{SongbookCatalog, SongbookEntry};

use crate::SongbookBackend;

/// Counts the changes of what guests are offered. Phones keep each version of the catalog for good, so a number must not
/// come back with another content, not even after the app was started again: the count begins at the current time.
#[derive(Debug)]
pub struct LibraryVersion(AtomicU64);

impl LibraryVersion {
    pub fn new() -> Self {
        // Seconds, as JavaScript counts exactly only up to 2^53.
        Self(AtomicU64::new(SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |since| since.as_secs())))
    }

    pub fn get(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }

    /// The library changed, a source came or went, or a song was marked or could not be loaded.
    pub fn changed(&self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }
}

impl Default for LibraryVersion {
    fn default() -> Self {
        Self::new()
    }
}

/// The catalog as the phones get it, built once per version (30,000 songs ≈ 0.5 MB).
#[derive(Default)]
pub(crate) struct CatalogCache(Mutex<Option<(u64, Bytes)>>);

impl CatalogCache {
    /// Compact JSON, gzipped. Phones that ask while it is built wait for the same one.
    pub async fn get<B: SongbookBackend>(&self, backend: &Arc<B>) -> io::Result<Bytes> {
        let mut kept = self.0.lock().await;
        let version = backend.library_version();
        if let Some((_, catalog)) = kept.as_ref().filter(|(of, _)| *of == version) {
            return Ok(catalog.clone());
        }

        let backend = backend.clone();
        let built = tokio::task::spawn_blocking(move || compress(&backend.catalog(), version));
        let catalog = Bytes::from(built.await.map_err(io::Error::other)??);
        log::info!("Songbook catalog v{version}: {} KB compressed", catalog.len() / 1024);
        *kept = Some((version, catalog.clone()));
        Ok(catalog)
    }
}

#[derive(Serialize)]
struct Payload<'a> {
    v: u64,
    languages: &'a [String],
    genres: &'a [String],
    songs: Vec<Row<'a>>,
}

/// An array, not an object, as there are thousands: id, title, artist, year, languages, genres, stars, USDB (0/1), duet
/// part descriptions (null for solo), duet (0/1), cover's tag (or null). The pages read them by position.
type Row<'a> =
    (&'a str, &'a str, &'a str, i32, &'a [usize], &'a [usize], i32, u8, Option<&'a [Option<String>; 2]>, u8, Option<&'a str>);

fn row(e: &SongbookEntry) -> Row<'_> {
    (
        &e.id,
        &e.title,
        &e.artist,
        e.year,
        &e.languages,
        &e.genres,
        e.stars,
        e.usdb.into(),
        e.duet.then_some(&e.voice_names),
        e.duet.into(),
        e.cover.as_deref(),
    )
}

fn compress(catalog: &SongbookCatalog, version: u64) -> io::Result<Vec<u8>> {
    let songs = catalog.songs.iter().map(row).collect();
    let payload = Payload { v: version, languages: &catalog.languages, genres: &catalog.genres, songs };
    // Once per version, and it is most of what a phone waits for
    gzipped(&payload, Compression::best())
}

pub(crate) fn gzipped(answer: &impl Serialize, how: Compression) -> io::Result<Vec<u8>> {
    let mut gzip = GzEncoder::new(Vec::new(), how);
    serde_json::to_writer(io::BufWriter::new(&mut gzip), answer)?;
    gzip.flush()?;
    gzip.finish()
}
