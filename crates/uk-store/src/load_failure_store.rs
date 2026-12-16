use std::sync::Arc;

use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::types::Type;
use uk_core::songs::{LoadFailure, LoadFailureStore, StoreError};

use crate::Database;

/// Songs that could not be loaded. The marks disappear by fingerprint or a successful load, not by a rescan.
pub struct SqliteLoadFailureStore {
    database: Arc<Database>,
}

impl SqliteLoadFailureStore {
    pub fn new(database: Arc<Database>) -> Self {
        Self { database }
    }
}

impl LoadFailureStore for SqliteLoadFailureStore {
    fn all(&self) -> Result<Vec<LoadFailure>, StoreError> {
        let connection = self.database.connection();
        let mut query = connection.prepare_cached("SELECT song_id, reason, at_utc, fingerprint FROM load_failures")?;
        let failures = query.query_map([], |row| {
            let at: String = row.get(2)?;
            let at_utc = DateTime::parse_from_rfc3339(&at)
                .map_err(|e| rusqlite::Error::FromSqlConversionFailure(2, Type::Text, Box::new(e)))?
                .with_timezone(&Utc);
            Ok(LoadFailure { song_id: row.get(0)?, reason: row.get(1)?, at_utc, fingerprint: row.get(3)? })
        })?;
        Ok(failures.collect::<Result<_, _>>()?)
    }

    fn save(&self, failure: &LoadFailure) -> Result<(), StoreError> {
        self.database.connection().execute(
            "INSERT OR REPLACE INTO load_failures (song_id, reason, at_utc, fingerprint) VALUES (?1, ?2, ?3, ?4)",
            (
                &failure.song_id,
                &failure.reason,
                failure.at_utc.to_rfc3339_opts(SecondsFormat::AutoSi, true),
                &failure.fingerprint,
            ),
        )?;
        Ok(())
    }

    fn remove(&self, song_id: &str) -> Result<(), StoreError> {
        self.database.connection().execute("DELETE FROM load_failures WHERE song_id = ?1", [song_id])?;
        Ok(())
    }
}
