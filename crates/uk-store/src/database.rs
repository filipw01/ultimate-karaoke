use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, Transaction};
use uk_core::songs::StoreError;

/// `library.db`: the song headers, the USDB song list and the songs that failed to load. Everything in it can be built
/// again (by a scan and a USDB sync), except for the failures. One connection, shared by the stores.
pub struct Database {
    connection: Mutex<Connection>,
    needs_rescan: bool,
}

// 2: is_duet (a library from version 1 never checked local songs for a second voice → needs a rescan).
// 3: instrumental_path, from #INSTRUMENTAL → rescan.
// 4: vocals_path, from #VOCALS → rescan.
// 5: tags, from #TAGS → rescan. The last version of Ultrastar DJ.
// 6: creator_session, from the song folder's .ultrastar-creator file → rescan.
const SCHEMA_VERSION: i64 = 6;

const ADDED_BY_VERSION: [(i64, &str); 5] = [
    (2, "ALTER TABLE songs ADD COLUMN is_duet INTEGER NOT NULL DEFAULT 0;"),
    (3, "ALTER TABLE songs ADD COLUMN instrumental_path TEXT;"),
    (4, "ALTER TABLE songs ADD COLUMN vocals_path TEXT;"),
    (5, "ALTER TABLE songs ADD COLUMN tags TEXT;"),
    (6, "ALTER TABLE songs ADD COLUMN creator_session TEXT;"),
];

const SONGS: &str = "
    CREATE TABLE IF NOT EXISTS songs (
        id TEXT PRIMARY KEY,
        source_id TEXT NOT NULL,
        title TEXT NOT NULL,
        artist TEXT NOT NULL,
        bpm REAL NOT NULL,
        gap_ms REAL NOT NULL,
        year INTEGER,
        language TEXT,
        genre TEXT,
        edition TEXT,
        creator TEXT,
        txt_path TEXT,
        audio_path TEXT,
        video_path TEXT,
        cover_path TEXT,
        background_path TEXT,
        youtube_id TEXT,
        video_gap_sec REAL,
        start_sec REAL,
        end_ms REAL,
        usdb_id INTEGER,
        usdb_views INTEGER,
        is_duet INTEGER NOT NULL DEFAULT 0,
        instrumental_path TEXT,
        vocals_path TEXT,
        tags TEXT,
        creator_session TEXT
    );
    CREATE INDEX IF NOT EXISTS ix_songs_source ON songs(source_id);
    CREATE INDEX IF NOT EXISTS ix_songs_artist_title ON songs(artist COLLATE NOCASE, title COLLATE NOCASE);
";

/// Their own tables: a rescan replaces the songs, these stay.
const OTHER_TABLES: &str = "
    CREATE TABLE IF NOT EXISTS load_failures (
        song_id TEXT PRIMARY KEY,
        reason TEXT NOT NULL,
        at_utc TEXT NOT NULL,
        fingerprint TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS usdb_catalog (
        song_id INTEGER PRIMARY KEY,
        artist TEXT NOT NULL,
        title TEXT NOT NULL,
        genre TEXT,
        year INTEGER,
        language TEXT,
        creator TEXT,
        edition TEXT,
        golden_notes INTEGER NOT NULL,
        rating REAL NOT NULL,
        views INTEGER NOT NULL,
        cover_url TEXT,
        usdb_mtime INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS ix_usdb_mtime ON usdb_catalog(usdb_mtime);
";

impl Database {
    /// Opens the file, creating it or upgrading an older one (also Ultrastar DJ's). A damaged file is put aside
    /// (`library.db.damaged`) and a new library begun: losing it must never prevent the start.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        match Self::open_existing(path) {
            Err(e) if is_damaged(e.as_ref()) => {
                log::error!("{} is damaged, starting a new library: {e}", path.display());
                put_aside(path)?;
                Self::open_existing(path)
            }
            result => result,
        }
    }

    fn open_existing(path: &Path) -> Result<Self, StoreError> {
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        let upgrade = connection.transaction()?;
        let needs_rescan = create_or_upgrade(&upgrade)?;
        upgrade.commit()?;
        Ok(Self { connection: Mutex::new(connection), needs_rescan })
    }

    /// Upgraded just now: the new columns are only filled by scanning the files again.
    pub fn needs_rescan(&self) -> bool {
        self.needs_rescan
    }

    pub(crate) fn connection(&self) -> MutexGuard<'_, Connection> {
        // A panic while it was held rolled its transaction back, so the connection is still good.
        self.connection.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn is_damaged(error: &(dyn Error + 'static)) -> bool {
    let code = error.downcast_ref::<rusqlite::Error>().and_then(rusqlite::Error::sqlite_error_code);
    matches!(code, Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt))
}

fn put_aside(path: &Path) -> io::Result<()> {
    let beside = |suffix: &str| {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    };
    std::fs::rename(path, beside(".damaged"))?;
    for leftover in ["-wal", "-shm"] {
        match std::fs::remove_file(beside(leftover)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }

    Ok(())
}

fn create_or_upgrade(database: &Transaction) -> Result<bool, StoreError> {
    let version: i64 = database.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version == 0 {
        database.execute_batch(SONGS)?;
    } else {
        for (_, change) in ADDED_BY_VERSION.iter().filter(|(added_by, _)| version < *added_by) {
            database.execute_batch(change)?;
        }
    }

    database.execute_batch(OTHER_TABLES)?;
    if version < SCHEMA_VERSION {
        database.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }

    Ok(version != 0 && version < SCHEMA_VERSION)
}
