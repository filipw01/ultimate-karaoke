use std::sync::Arc;

use rusqlite::params;
use uk_core::songs::{StoreError, UsdbCatalog, UsdbCatalogEntry, UsdbWatermark};

use crate::Database;

/// The USDB song list, about 27,000 rows, merged by each sync.
pub struct SqliteUsdbCatalog {
    database: Arc<Database>,
}

impl SqliteUsdbCatalog {
    pub fn new(database: Arc<Database>) -> Self {
        Self { database }
    }
}

impl UsdbCatalog for SqliteUsdbCatalog {
    fn count(&self) -> Result<usize, StoreError> {
        let connection = self.database.connection();
        let count: i64 = connection.query_row("SELECT COUNT(*) FROM usdb_catalog", [], |row| row.get(0))?;
        Ok(usize::try_from(count)?)
    }

    fn all(&self) -> Result<Vec<UsdbCatalogEntry>, StoreError> {
        let connection = self.database.connection();
        let mut query = connection.prepare_cached("SELECT * FROM usdb_catalog")?;
        let entries = query.query_map([], |row| {
            Ok(UsdbCatalogEntry {
                song_id: row.get("song_id")?,
                artist: row.get("artist")?,
                title: row.get("title")?,
                genre: row.get("genre")?,
                year: row.get("year")?,
                language: row.get("language")?,
                creator: row.get("creator")?,
                edition: row.get("edition")?,
                golden_notes: row.get("golden_notes")?,
                rating: row.get("rating")?,
                views: row.get("views")?,
                cover_url: row.get("cover_url")?,
                usdb_mtime: row.get("usdb_mtime")?,
            })
        })?;
        Ok(entries.collect::<Result<_, _>>()?)
    }

    fn upsert(&self, entries: &[UsdbCatalogEntry]) -> Result<(), StoreError> {
        let mut connection = self.database.connection();
        let transaction = connection.transaction()?;
        {
            let mut upsert = transaction.prepare_cached(
                "INSERT OR REPLACE INTO usdb_catalog (song_id, artist, title, genre, year, language, creator, edition,
                    golden_notes, rating, views, cover_url, usdb_mtime)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            )?;
            for e in entries {
                upsert.execute(params![
                    e.song_id,
                    e.artist,
                    e.title,
                    e.genre,
                    e.year,
                    e.language,
                    e.creator,
                    e.edition,
                    e.golden_notes,
                    e.rating,
                    e.views,
                    e.cover_url,
                    e.usdb_mtime,
                ])?;
            }
        }

        transaction.commit()?;
        Ok(())
    }

    fn clear(&self) -> Result<(), StoreError> {
        self.database.connection().execute("DELETE FROM usdb_catalog", [])?;
        Ok(())
    }

    fn watermark(&self) -> Result<UsdbWatermark, StoreError> {
        let connection = self.database.connection();
        let last_mtime: Option<i64> = connection.query_row("SELECT MAX(usdb_mtime) FROM usdb_catalog", [], |row| row.get(0))?;
        let Some(last_mtime) = last_mtime else { return Ok(UsdbWatermark::default()) };
        let mut query = connection.prepare_cached("SELECT song_id FROM usdb_catalog WHERE usdb_mtime = ?1")?;
        let ids = query.query_map([last_mtime], |row| row.get(0))?.collect::<Result<_, _>>()?;
        Ok(UsdbWatermark { last_mtime, ids })
    }
}
