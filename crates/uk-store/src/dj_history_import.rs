use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rusqlite::{Connection, Transaction};
use uk_core::songs::StoreError;

use crate::Database;
use crate::database::{has_column, utc_text};

/// What came new from Ultrastar DJ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DjHistory {
    pub sessions: usize,
    pub performances: usize,
    pub ratings: usize,
}

/// Takes over Ultrastar DJ's singing sessions, the songs sung and the guests' ratings. What is here already is neither
/// doubled nor replaced (a rating only by a later one of the same phone), so it may run again. Nothing in `dj_data_folder`
/// is changed: the database is read in a copy, which is gone afterwards.
pub fn import_ultrastar_dj_history(dj_data_folder: &Path, database: &Database) -> Result<DjHistory, StoreError> {
    let Some(copy) = Copy::of(&dj_data_folder.join("library.db"), database.path())? else {
        return Ok(DjHistory::default());
    };
    let mut connection = database.connection();
    connection.execute("ATTACH DATABASE ?1 AS dj", [copy.path.to_string_lossy()])?;
    let imported = merge(&mut connection);
    let detached = connection.execute_batch("DETACH DATABASE dj");
    let imported = imported?;
    detached?;
    Ok(imported)
}

fn merge(connection: &mut Connection) -> Result<DjHistory, StoreError> {
    let transaction = connection.transaction()?;
    let mut imported = DjHistory::default();
    // Older versions of DJ have no such tables.
    if has_column(&transaction, "dj", "singing_sessions", "id")? {
        imported.sessions = merge_sessions(&transaction)?;
    }

    if has_column(&transaction, "dj", "performance_singers", "performance_id")? {
        imported.performances = merge_performances(&transaction)?;
        end_second_open_sessions(&transaction)?;
    }

    if has_column(&transaction, "dj", "song_ratings", "song_id")? {
        imported.ratings = transaction.execute(
            "INSERT INTO song_ratings (song_id, client_id, liked, accuracy, at_utc, artist, title)
             SELECT song_id, client_id, liked, accuracy, at_utc, artist, title FROM dj.song_ratings WHERE true
             ON CONFLICT DO UPDATE SET liked = excluded.liked, accuracy = excluded.accuracy, at_utc = excluded.at_utc
             WHERE julianday(excluded.at_utc) > julianday(song_ratings.at_utc)",
            [],
        )?;
    }

    transaction.commit()?;
    Ok(imported)
}

/// The moment a session or a song started tells them apart: the ids are each app's own.
fn merge_sessions(transaction: &Transaction) -> rusqlite::Result<usize> {
    transaction.execute(
        "INSERT INTO singing_sessions (name, started_utc, ended_utc)
         SELECT name, started_utc, ended_utc FROM dj.singing_sessions AS theirs
         WHERE NOT EXISTS (SELECT 1 FROM main.singing_sessions AS ours WHERE ours.started_utc = theirs.started_utc)
         ORDER BY theirs.id",
        [],
    )
}

fn merge_performances(transaction: &Transaction) -> rusqlite::Result<usize> {
    let last_before: i64 = transaction.query_row("SELECT coalesce(max(id), 0) FROM main.performances", [], |row| row.get(0))?;
    let count = transaction.execute(
        "INSERT INTO performances
         (session_id, song_id, artist, title, started_utc, sung_sec, length_sec, finished, difficulty, speed)
         SELECT (SELECT ours.id FROM dj.singing_sessions AS theirs
                 JOIN main.singing_sessions AS ours ON ours.started_utc = theirs.started_utc
                 WHERE theirs.id = sung.session_id),
                song_id, artist, title, started_utc, sung_sec, length_sec, finished, difficulty, speed
         FROM dj.performances AS sung
         WHERE NOT EXISTS (SELECT 1 FROM main.performances AS ours
                           WHERE ours.started_utc = sung.started_utc AND ours.song_id = sung.song_id)
         ORDER BY sung.id",
        [],
    )?;
    let sang = if has_column(transaction, "dj", "performance_singers", "sang")? { "singer.sang" } else { "NULL" };
    transaction.execute(
        &format!(
            "INSERT INTO performance_singers
             (performance_id, player_id, name, voice, score, max_score, possible_score, difficulty, sang)
             SELECT ours.id, singer.player_id, singer.name, singer.voice, singer.score, singer.max_score,
                    singer.possible_score, singer.difficulty, {sang}
             FROM dj.performance_singers AS singer
             JOIN dj.performances AS theirs ON theirs.id = singer.performance_id
             JOIN main.performances AS ours ON ours.started_utc = theirs.started_utc AND ours.song_id = theirs.song_id
             WHERE ours.id > ?1"
        ),
        [last_before],
    )?;
    Ok(count)
}

/// At most one may be open. Of several the one that began last stays so; the others ended with their last song.
fn end_second_open_sessions(transaction: &Transaction) -> Result<(), StoreError> {
    let mut query = transaction.prepare(
        "SELECT id, coalesce((SELECT max(started_utc) FROM main.performances WHERE session_id = s.id), started_utc)
         FROM main.singing_sessions AS s WHERE ended_utc IS NULL ORDER BY started_utc DESC LIMIT -1 OFFSET 1",
    )?;
    let open = query.query_map([], |row| Ok((row.get::<_, i64>(0)?, crate::database::read_utc(row, 1)?)))?;
    for session in open.collect::<Result<Vec<_>, _>>()? {
        let (id, ended_at_utc) = session;
        transaction.execute("UPDATE main.singing_sessions SET ended_utc = ?2 WHERE id = ?1", (id, utc_text(ended_at_utc)))?;
    }

    Ok(())
}

/// A copy next to our own database, with what is not yet written into the main file. Merely opening the original would
/// write files beside it.
struct Copy {
    path: PathBuf,
}

impl Copy {
    /// `None`: there is nothing to copy.
    fn of(original: &Path, ours: &Path) -> io::Result<Option<Self>> {
        let copy = Self { path: with_suffix(ours, ".from-dj") };
        copy.remove();
        match fs::copy(original, &copy.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        match fs::copy(with_suffix(original, "-wal"), with_suffix(&copy.path, "-wal")) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(Some(copy)),
        }
    }

    fn remove(&self) {
        for suffix in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(with_suffix(&self.path, suffix));
        }
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        self.remove();
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}
