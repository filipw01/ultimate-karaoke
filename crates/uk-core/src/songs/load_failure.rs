use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::Song;

/// A song that could not be loaded for a reason of its own (no YouTube link, video removed, broken file) — marked in
/// the library until it loads again or changes. Connection trouble is never recorded: the song itself is fine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadFailure {
    /// [`Song::id`].
    pub song_id: String,
    /// The sentence the host saw.
    pub reason: String,
    pub at_utc: DateTime<Utc>,
    /// The song's version when it failed ([`fingerprint_of`](Self::fingerprint_of)); another version clears the mark.
    pub fingerprint: String,
}

impl LoadFailure {
    /// What identifies this version of the song: USDB's change time, or the local .txt's modification time. A song
    /// fixed on USDB or edited locally gets a new fingerprint, so an old failure no longer applies.
    ///
    /// `last_write_utc` gives a file's modification time, or `None` if the file is missing.
    pub fn fingerprint_of(song: &Song, last_write_utc: impl Fn(&str) -> Option<DateTime<Utc>>) -> String {
        if song.usdb_id.is_some() {
            return format!("usdb:{}", song.usdb_mtime.unwrap_or(0));
        }

        match song.txt_path.as_deref().and_then(last_write_utc) {
            Some(time) => format!("txt:{}", dotnet_ticks(time)),
            None => "txt:missing".to_owned(),
        }
    }

    /// Still about this version of the song.
    pub fn applies_to(&self, song: &Song, last_write_utc: impl Fn(&str) -> Option<DateTime<Utc>>) -> bool {
        Self::fingerprint_of(song, last_write_utc) == self.fingerprint
    }
}

/// `DateTime.Ticks` (100 ns steps since year 1), the unit of the fingerprints in the library database: another one would make every stored one
/// invalid.
fn dotnet_ticks(time: DateTime<Utc>) -> i64 {
    const TICKS_PER_SEC: i64 = 10_000_000;
    const UNIX_EPOCH_TICKS: i64 = 621_355_968_000_000_000;
    UNIX_EPOCH_TICKS + time.timestamp() * TICKS_PER_SEC + i64::from(time.timestamp_subsec_nanos() / 100)
}
