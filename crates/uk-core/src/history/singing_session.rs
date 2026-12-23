use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

use super::Performance;
use crate::players::clean_name;

/// A party or an evening of singing. It opens with its first song and ends by itself when nobody sang for
/// [`EVENING_IDLE`](Self::EVENING_IDLE); older ones were started and ended by hand and keep those bounds. The songs that end while it is open belong to it
/// ([`Performance::session_id`](super::Performance::session_id)). At most one is open; it stays open over a restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SingingSession {
    pub id: i64,
    /// As the host typed it; `None`: the interface shows the day it started.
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

    /// An evening is over when no song has been sung for this long; a party past midnight stays one.
    pub const EVENING_IDLE: TimeDelta = TimeDelta::hours(6);

    /// When the last of `songs` (this session's) ended; its start if none was sung.
    pub fn last_sung<'a>(&self, songs: impl IntoIterator<Item = &'a Performance>) -> DateTime<Utc> {
        songs.into_iter().map(Performance::ended_at_utc).fold(self.started_at_utc, DateTime::max)
    }

    /// Open, and nothing sung between `last_sung` and `now` for [`EVENING_IDLE`](Self::EVENING_IDLE) or longer.
    pub fn is_over_at(&self, last_sung: DateTime<Utc>, now: DateTime<Utc>) -> bool {
        self.is_open() && Self::is_idle(last_sung, now)
    }

    /// The same rule for the names of an evening, with or without a session: nobody sang and nobody changed the names or
    /// the queue since `last` for [`EVENING_IDLE`](Self::EVENING_IDLE) or longer.
    pub fn is_idle(last: DateTime<Utc>, now: DateTime<Utc>) -> bool {
        now - last >= Self::EVENING_IDLE
    }
}
