use chrono::{DateTime, Utc};

use super::{Performance, SingingSession};
use crate::songs::StoreError;

/// Persists the score history in the library database, in tables of its own: a rescan replaces the songs, this stays.
pub trait SingingHistoryStore: Send + Sync {
    /// Oldest first.
    fn performances(&self) -> Result<Vec<Performance>, StoreError>;
    /// Oldest first.
    fn sessions(&self) -> Result<Vec<SingingSession>, StoreError>;
    /// Stores a new one and returns its id.
    fn add(&self, performance: &Performance) -> Result<i64, StoreError>;
    fn start_session(&self, name: Option<&str>, started_at_utc: DateTime<Utc>) -> Result<SingingSession, StoreError>;
    fn end_session(&self, session_id: i64, ended_at_utc: DateTime<Utc>) -> Result<(), StoreError>;
    /// An ended one with everything sung in it, all or nothing. `false`: there is none, or it is open.
    fn remove_session(&self, session_id: i64) -> Result<bool, StoreError>;
}
