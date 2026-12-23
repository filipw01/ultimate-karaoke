use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};

use crate::songs::Song;

/// A queued song as kept over a restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedQueueEntry {
    pub song_id: String,
    /// Who requested it on the songbook, if anyone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guest: Option<String>,
}

/// A guest's request the host had not decided yet when the app closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRequest {
    pub song_id: String,
    pub guest: String,
    pub at: DateTime<Utc>,
}

/// The queue and the waiting requests, kept so a restart or crash mid-party loses nothing. Not kept: the songbook's side
/// (which phone asked, accepted or dismissed requests) — the restored ones are no longer connected to a phone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedParty {
    #[serde(deserialize_with = "null_as_empty")]
    pub queue: Vec<SavedQueueEntry>,
    #[serde(deserialize_with = "null_as_empty")]
    pub requests: Vec<SavedRequest>,
}

fn null_as_empty<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Vec<T>, D::Error> {
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RestoredParty {
    /// Songs with the guest who asked for them.
    pub queue: Vec<(Song, Option<String>)>,
    pub requests: Vec<(Song, SavedRequest)>,
}

impl SavedParty {
    /// The saved entries whose songs are still in the library, in their order. Songs gone completely (folder removed,
    /// USDB song deleted) are skipped; songs only unavailable right now (drive unplugged, USDB offline) are kept.
    pub fn restore(&self, find: impl Fn(&str) -> Option<Song>) -> RestoredParty {
        let mut party = RestoredParty::default();
        for entry in &self.queue {
            if let Some(song) = find(&entry.song_id) {
                party.queue.push((song, entry.guest.clone().filter(|g| !g.trim().is_empty())));
            }
        }

        for request in &self.requests {
            // One wish per song, as on the songbook; a song already queued is no longer waiting.
            let Some(song) = find(&request.song_id) else { continue };
            if !party.queue.iter().any(|(s, _)| s.id == song.id) && !party.requests.iter().any(|(s, _)| s.id == song.id) {
                party.requests.push((song, request.clone()));
            }
        }

        party
    }
}
