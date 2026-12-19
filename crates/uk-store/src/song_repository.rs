use std::path::{MAIN_SEPARATOR, Path};
use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension, Row, params};
use uk_core::songs::{Song, SongRepository, StoreError};

use crate::Database;

/// One row per song header of the local sources; notes are never stored (they are parsed when a song is loaded).
pub struct SqliteSongRepository {
    database: Arc<Database>,
}

/// Single songs that changed on disk.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartChanges {
    /// New or changed: the rows to write.
    pub updated: Vec<Song>,
    /// Ids of songs whose chart is gone.
    pub removed: Vec<String>,
}

impl ChartChanges {
    pub fn is_empty(&self) -> bool {
        self.updated.is_empty() && self.removed.is_empty()
    }
}

impl SqliteSongRepository {
    pub fn new(database: Arc<Database>) -> Self {
        Self { database }
    }

    /// Writes and removes single songs in one transaction.
    pub fn apply(&self, changes: &ChartChanges) -> Result<(), StoreError> {
        let mut connection = self.database.connection();
        let transaction = connection.transaction()?;
        for id in &changes.removed {
            transaction.execute("DELETE FROM songs WHERE id = ?1", [id])?;
        }

        insert(&transaction, &changes.updated)?;
        transaction.commit()?;
        Ok(())
    }

    /// The song of a chart, as it is stored.
    pub fn by_chart(&self, source_id: &str, txt_path: &str) -> Result<Option<Song>, StoreError> {
        let connection = self.database.connection();
        let mut query = connection.prepare_cached("SELECT * FROM songs WHERE id = ?1")?;
        Ok(query.query_row([format!("{source_id}::{txt_path}")], song_of).optional()?)
    }

    /// The songs of a source whose chart is `path` or somewhere below it.
    pub fn at_or_below(&self, source_id: &str, path: &Path) -> Result<Vec<Song>, StoreError> {
        let id = format!("{source_id}::{}", path.to_string_lossy());
        // Ids start with the source and the path, so the songs of a folder are one range of the primary key.
        let below = format!("{}{MAIN_SEPARATOR}", id.trim_end_matches(MAIN_SEPARATOR));
        let end = format!("{}{}", &below[..below.len() - 1], char::from(MAIN_SEPARATOR as u8 + 1));
        let connection = self.database.connection();
        let mut query = connection.prepare_cached("SELECT * FROM songs WHERE id = ?1 OR (id > ?2 AND id < ?3)")?;
        let songs = query.query_map([&id, &below, &end], song_of)?;
        Ok(songs.collect::<Result<_, _>>()?)
    }
}

impl SongRepository for SqliteSongRepository {
    fn replace_source(&self, source_id: &str, songs: &[Song]) -> Result<(), StoreError> {
        let mut connection = self.database.connection();
        let transaction = connection.transaction()?;
        transaction.execute("DELETE FROM songs WHERE source_id = ?1", [source_id])?;
        insert(&transaction, songs)?;
        transaction.commit()?;
        Ok(())
    }

    fn remove_source(&self, source_id: &str) -> Result<(), StoreError> {
        self.database.connection().execute("DELETE FROM songs WHERE source_id = ?1", [source_id])?;
        Ok(())
    }

    fn all(&self) -> Result<Vec<Song>, StoreError> {
        let connection = self.database.connection();
        let mut query = connection.prepare_cached("SELECT * FROM songs ORDER BY artist COLLATE NOCASE, title COLLATE NOCASE")?;
        let songs = query.query_map([], song_of)?;
        Ok(songs.collect::<Result<_, _>>()?)
    }

    fn count_by_source(&self, source_id: &str) -> Result<usize, StoreError> {
        let connection = self.database.connection();
        let count: i64 =
            connection.query_row("SELECT COUNT(*) FROM songs WHERE source_id = ?1", [source_id], |row| row.get(0))?;
        Ok(usize::try_from(count)?)
    }

    fn needs_rescan(&self) -> bool {
        self.database.needs_rescan()
    }
}

fn insert(connection: &Connection, songs: &[Song]) -> rusqlite::Result<()> {
    let mut insert = connection.prepare_cached(
        "INSERT OR REPLACE INTO songs (id, source_id, title, artist, bpm, gap_ms, year, language, genre, edition, creator,
            txt_path, audio_path, instrumental_path, vocals_path, video_path, cover_path, background_path, youtube_id,
            video_gap_sec, start_sec, end_ms, usdb_id, usdb_views, is_duet, tags, creator_session, voice1, voice2)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23,
            ?24, ?25, ?26, ?27, ?28, ?29)",
    )?;
    for s in songs {
        insert.execute(params![
            s.id,
            s.source_id,
            s.title,
            s.artist,
            s.bpm,
            s.gap_ms,
            s.year,
            s.language,
            s.genre,
            s.edition,
            s.creator,
            s.txt_path,
            s.audio_path,
            s.instrumental_path,
            s.vocals_path,
            s.video_path,
            s.cover_path,
            s.background_path,
            s.youtube_id,
            s.video_gap_sec,
            s.start_sec,
            s.end_ms,
            s.usdb_id,
            s.usdb_views,
            s.is_duet,
            s.tags,
            s.creator_session,
            s.voice1,
            s.voice2,
        ])?;
    }

    Ok(())
}

fn song_of(row: &Row) -> rusqlite::Result<Song> {
    Ok(Song {
        id: row.get("id")?,
        source_id: row.get("source_id")?,
        title: row.get("title")?,
        artist: row.get("artist")?,
        bpm: row.get("bpm")?,
        gap_ms: row.get("gap_ms")?,
        year: row.get("year")?,
        language: row.get("language")?,
        genre: row.get("genre")?,
        edition: row.get("edition")?,
        creator: row.get("creator")?,
        txt_path: row.get("txt_path")?,
        audio_path: row.get("audio_path")?,
        instrumental_path: row.get("instrumental_path")?,
        vocals_path: row.get("vocals_path")?,
        video_path: row.get("video_path")?,
        cover_path: row.get("cover_path")?,
        background_path: row.get("background_path")?,
        youtube_id: row.get("youtube_id")?,
        video_gap_sec: row.get("video_gap_sec")?,
        start_sec: row.get("start_sec")?,
        end_ms: row.get("end_ms")?,
        usdb_id: row.get("usdb_id")?,
        usdb_views: row.get("usdb_views")?,
        is_duet: row.get("is_duet")?,
        tags: row.get("tags")?,
        creator_session: row.get("creator_session")?,
        voice1: row.get("voice1")?,
        voice2: row.get("voice2")?,
        ..Song::default()
    })
}
