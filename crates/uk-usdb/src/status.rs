use std::fmt;

use uk_core::localization::text;

/// What the account is doing; prints as the sentence for Song Sources.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum UsdbStatus {
    /// Nothing yet.
    #[default]
    Idle,
    NoInternet,
    /// Internet works, USDB does not.
    Offline {
        error: String,
    },
    Connecting,
    LoginRejected,
    Connected {
        username: String,
    },
    /// Looking for changes since the last sync.
    CheckingChanges,
    /// Full sync.
    Downloading {
        songs: usize,
    },
    /// `updated`: set after a sync of the changes only.
    Synced {
        songs: usize,
        updated: Option<usize>,
    },
    /// Stopped by the host. After a full sync the next one starts over, replacing what is there.
    Stopped {
        songs: usize,
        full: bool,
    },
    SyncFailed {
        error: String,
    },
    Disconnected,
}

impl fmt::Display for UsdbStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sentence = match self {
            Self::Idle => String::new(),
            Self::NoInternet => text::get("usdb.offline_no_internet", "Offline — no internet connection"),
            Self::Offline { error } => text::format("usdb.offline_error", "Offline — {0}", &[error.as_str().into()]),
            Self::Connecting => text::get("usdb.connecting", "Connecting…"),
            Self::LoginRejected => text::get("usdb.login_rejected", "Login rejected — check username and password"),
            Self::Connected { username } => text::format("usdb.connected_as", "Connected as {0}", &[username.as_str().into()]),
            Self::CheckingChanges => text::get("usdb.checking_changes", "Checking for changes…"),
            Self::Downloading { songs: 0 } => text::get("usdb.downloading_catalog", "Downloading catalog…"),
            Self::Downloading { songs } => {
                text::format("usdb.downloading_catalog_n", "Downloading catalog… {0:N0} songs", &[(*songs).into()])
            }
            Self::Synced { songs, updated } => {
                let total = text::format("usdb.n_songs", "{0:N0} USDB songs", &[(*songs).into()]);
                let changed = updated.map(|n| text::format("usdb.n_updated", " ({0:N0} updated)", &[n.into()]));
                total + &changed.unwrap_or_default()
            }
            Self::Stopped { songs, full } => {
                let so_far = text::format("usdb.sync_stopped", "Sync stopped — {0:N0} songs so far", &[(*songs).into()]);
                so_far + &if *full { text::get("usdb.resume_with_sync", ", resume with Sync") } else { String::new() }
            }
            Self::SyncFailed { error } => text::format("usdb.sync_failed", "Sync failed — {0}", &[error.as_str().into()]),
            Self::Disconnected => text::get("usdb.disconnected", "Disconnected"),
        };
        f.write_str(&sentence)
    }
}
