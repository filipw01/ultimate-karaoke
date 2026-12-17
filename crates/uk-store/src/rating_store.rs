use std::sync::Arc;

use uk_core::songs::{SongRating, SongRatingStore, StoreError};

use crate::Database;
use crate::database::{read_utc, utc_text};

/// Guests' ratings: one row per song and phone.
pub struct SqliteSongRatingStore {
    database: Arc<Database>,
}

impl SqliteSongRatingStore {
    pub fn new(database: Arc<Database>) -> Self {
        Self { database }
    }
}

impl SongRatingStore for SqliteSongRatingStore {
    fn all(&self) -> Result<Vec<SongRating>, StoreError> {
        let connection = self.database.connection();
        let sql = "SELECT song_id, client_id, liked, accuracy, at_utc, artist, title FROM song_ratings";
        let mut query = connection.prepare_cached(sql)?;
        let ratings = query.query_map([], |row| {
            Ok(SongRating {
                song_id: row.get(0)?,
                client_id: row.get(1)?,
                liked: row.get(2)?,
                accuracy: row.get(3)?,
                at_utc: read_utc(row, 4)?,
                artist: row.get(5)?,
                title: row.get(6)?,
            })
        })?;
        Ok(ratings.collect::<Result<_, _>>()?)
    }

    fn save(&self, rating: &SongRating) -> Result<(), StoreError> {
        self.database.connection().execute(
            "INSERT OR REPLACE INTO song_ratings (song_id, client_id, liked, accuracy, at_utc, artist, title)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (
                &rating.song_id,
                &rating.client_id,
                rating.liked,
                rating.accuracy,
                utc_text(rating.at_utc),
                &rating.artist,
                &rating.title,
            ),
        )?;
        Ok(())
    }

    fn move_song(&self, from_song_id: &str, to_song_id: &str) -> Result<(), StoreError> {
        let sql = "UPDATE song_ratings SET song_id = ?2 WHERE song_id = ?1";
        self.database.connection().execute(sql, [from_song_id, to_song_id])?;
        Ok(())
    }
}
