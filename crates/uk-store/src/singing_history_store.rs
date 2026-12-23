use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use rusqlite::params;
use uk_core::game::Difficulty;
use uk_core::history::{Performance, SingerResult, SingingHistoryStore, SingingSession};
use uk_core::songs::StoreError;

use crate::Database;
use crate::database::{parse_utc, read_utc, utc_text};

/// The score history: songs, who sang them, and the sessions they belong to.
pub struct SqliteSingingHistoryStore {
    database: Arc<Database>,
}

impl SqliteSingingHistoryStore {
    pub fn new(database: Arc<Database>) -> Self {
        Self { database }
    }
}

impl SingingHistoryStore for SqliteSingingHistoryStore {
    fn performances(&self) -> Result<Vec<Performance>, StoreError> {
        let connection = self.database.connection();
        let mut singers: HashMap<i64, Vec<SingerResult>> = HashMap::new();
        let mut query = connection.prepare_cached(
            "SELECT performance_id, player_id, name, voice, score, max_score, possible_score, difficulty, sang, mic_name
             FROM performance_singers ORDER BY performance_id, player_id",
        )?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            singers.entry(row.get(0)?).or_default().push(SingerResult {
                player_id: row.get(1)?,
                name: row.get(2)?,
                voice: row.get(3)?,
                score: row.get(4)?,
                max_score: row.get(5)?,
                possible_score: row.get(6)?,
                difficulty: difficulty_of(row.get(7)?),
                sang: row.get(8)?,
                mic_name: row.get(9)?,
            });
        }

        let mut query = connection.prepare_cached(
            "SELECT id, song_id, artist, title, started_utc, sung_sec, length_sec, finished, difficulty, speed, session_id
             FROM performances ORDER BY started_utc, id",
        )?;
        let performances = query.query_map([], |row| {
            let id = row.get(0)?;
            Ok(Performance {
                id,
                song_id: row.get(1)?,
                artist: row.get(2)?,
                title: row.get(3)?,
                started_at_utc: read_utc(row, 4)?,
                sung_sec: row.get(5)?,
                length_sec: row.get(6)?,
                finished: row.get(7)?,
                difficulty: difficulty_of(row.get(8)?),
                speed: row.get(9)?,
                session_id: row.get(10)?,
                singers: singers.remove(&id).unwrap_or_default(),
            })
        })?;
        Ok(performances.collect::<Result<_, _>>()?)
    }

    fn sessions(&self) -> Result<Vec<SingingSession>, StoreError> {
        let connection = self.database.connection();
        let sql = "SELECT id, name, started_utc, ended_utc FROM singing_sessions ORDER BY started_utc, id";
        let mut query = connection.prepare_cached(sql)?;
        let sessions = query.query_map([], |row| {
            Ok(SingingSession {
                id: row.get(0)?,
                name: row.get(1)?,
                started_at_utc: read_utc(row, 2)?,
                ended_at_utc: row.get::<_, Option<String>>(3)?.map(|ended| parse_utc(&ended, 3)).transpose()?,
            })
        })?;
        Ok(sessions.collect::<Result<_, _>>()?)
    }

    fn add(&self, performance: &Performance) -> Result<i64, StoreError> {
        let mut connection = self.database.connection();
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO performances
             (session_id, song_id, artist, title, started_utc, sung_sec, length_sec, finished, difficulty, speed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                performance.session_id,
                performance.song_id,
                performance.artist,
                performance.title,
                utc_text(performance.started_at_utc),
                performance.sung_sec,
                performance.length_sec,
                performance.finished,
                performance.difficulty.map(name_of),
                performance.speed,
            ],
        )?;
        let id = transaction.last_insert_rowid();
        for singer in &performance.singers {
            transaction.execute(
                "INSERT INTO performance_singers
                 (performance_id, player_id, name, voice, score, max_score, possible_score, difficulty, sang, mic_name)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    id,
                    singer.player_id,
                    singer.name,
                    singer.voice,
                    singer.score,
                    singer.max_score,
                    singer.possible_score,
                    singer.difficulty.map(name_of),
                    singer.sang,
                    singer.mic_name,
                ],
            )?;
        }

        transaction.commit()?;
        Ok(id)
    }

    fn start_session(&self, name: Option<&str>, started_at_utc: DateTime<Utc>) -> Result<SingingSession, StoreError> {
        let connection = self.database.connection();
        let sql = "INSERT INTO singing_sessions (name, started_utc) VALUES (?1, ?2)";
        connection.execute(sql, (name, utc_text(started_at_utc)))?;
        let (id, name) = (connection.last_insert_rowid(), name.map(str::to_owned));
        Ok(SingingSession { id, name, started_at_utc, ended_at_utc: None })
    }

    fn end_session(&self, session_id: i64, ended_at_utc: DateTime<Utc>) -> Result<(), StoreError> {
        let sql = "UPDATE singing_sessions SET ended_utc = ?2 WHERE id = ?1";
        self.database.connection().execute(sql, (session_id, utc_text(ended_at_utc)))?;
        Ok(())
    }

    fn remove_session(&self, session_id: i64) -> Result<bool, StoreError> {
        let mut connection = self.database.connection();
        let transaction = connection.transaction()?;
        let sql = "DELETE FROM singing_sessions WHERE id = ?1 AND ended_utc IS NOT NULL";
        if transaction.execute(sql, [session_id])? == 0 {
            return Ok(false);
        }
        let sql = "DELETE FROM performance_singers WHERE performance_id IN (SELECT id FROM performances WHERE session_id = ?1)";
        transaction.execute(sql, [session_id])?;
        transaction.execute("DELETE FROM performances WHERE session_id = ?1", [session_id])?;
        transaction.commit()?;
        Ok(true)
    }
}

const DIFFICULTIES: [(Difficulty, &str); 3] =
    [(Difficulty::Easy, "Easy"), (Difficulty::Medium, "Medium"), (Difficulty::Hard, "Hard")];

fn name_of(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Easy => DIFFICULTIES[0].1,
        Difficulty::Medium => DIFFICULTIES[1].1,
        Difficulty::Hard => DIFFICULTIES[2].1,
    }
}

/// One this version does not know (written by a newer one) is `None`, as with singers on different ones.
fn difficulty_of(name: Option<String>) -> Option<Difficulty> {
    let name = name?;
    DIFFICULTIES.iter().find(|(_, known)| *known == name).map(|(difficulty, _)| *difficulty)
}
