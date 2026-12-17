use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::players::clean_name;

/// A party or an evening of singing, started and ended by the DJ: the songs that end while it is open belong to it
/// ([`Performance::session_id`](super::Performance::session_id)). At most one is open; it stays open over a restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SingingSession {
    pub id: i64,
    /// As the DJ typed it; `None`: the interface shows the day it started.
    pub name: Option<String>,
    pub started_at_utc: DateTime<Utc>,
    /// `None` while open.
    pub ended_at_utc: Option<DateTime<Utc>>,
}

impl SingingSession {
    pub const MAX_NAME_LENGTH: usize = 40;

    pub fn is_open(&self) -> bool {
        self.ended_at_utc.is_none()
    }

    /// A typed name as kept: trimmed, inner spaces collapsed, at most [`MAX_NAME_LENGTH`](Self::MAX_NAME_LENGTH)
    /// characters; blank → `None`.
    pub fn clean_name(typed: &str) -> Option<String> {
        clean_name(typed, Self::MAX_NAME_LENGTH)
    }
}
