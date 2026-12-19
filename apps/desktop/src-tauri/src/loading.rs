//! From a row of the library to a song that can be sung: the text of a USDB song is fetched, the files are checked, the
//! notes are read. What failed for a reason of its own is marked in the library until it loads again or changes.

use std::collections::HashMap;
use std::sync::Mutex;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;
use uk_app::playback::Problem;
use uk_core::localization::text;
use uk_core::songs::ultrastar_parser::{parse_header, parse_notes};
use uk_core::songs::{LoadFailure, LoadFailureStore, Song, source_availability, validate};
use uk_store::{DiskFiles, Library, SqliteLoadFailureStore, last_write_utc, with_notes};

use crate::desktop::lock;
use crate::usdb::Usdb;

/// Why a song cannot be sung.
#[derive(Debug, PartialEq)]
pub struct LoadError {
    pub message: String,
    /// It is the song, not the connection or the drive.
    pub is_of_the_song: bool,
}

impl LoadError {
    fn of_the_song(message: String) -> Self {
        Self { message, is_of_the_song: true }
    }

    fn passing(message: String) -> Self {
        Self { message, is_of_the_song: false }
    }
}

impl From<LoadError> for Problem {
    fn from(error: LoadError) -> Self {
        let reasons = error.message.lines().map(String::from).collect();
        Self { reasons, is_of_the_song: error.is_of_the_song, ..Self::passing(error.message) }
    }
}

/// Waits for USDB if the song's text is not on this computer.
pub fn resolve(song: &Song, library: &Library, usdb: &Usdb) -> Result<Song, LoadError> {
    let Some(usdb_id) = song.usdb_id else {
        // An unplugged drive: say so, instead of "audio file not found"
        if !library.is_reachable_now(&song.source_id) {
            return Err(LoadError::passing(source_availability::not_connected(&library.source_label(&song.source_id))));
        }
        return checked(song);
    };
    let text = usdb.song_text(usdb_id, song.usdb_mtime).map_err(LoadError::passing)?;
    let song = with_usdb_text(song, &text);
    if !song.has_youtube() {
        let english = "This USDB song has no YouTube link — nothing to play.";
        return Err(LoadError::of_the_song(text::get("load.no_youtube", english)));
    }
    checked(&song)
}

fn checked(song: &Song) -> Result<Song, LoadError> {
    let check = validate(song, &DiskFiles);
    if !check.is_valid() {
        let reasons: Vec<_> = check.errors.into_iter().map(|error| error.message).collect();
        return Err(LoadError::of_the_song(reasons.join("\n")));
    }
    let song = with_notes(&check.song).map_err(|e| LoadError::of_the_song(e.to_string()))?;
    if song.notes.as_ref().is_none_or(Vec::is_empty) {
        return Err(LoadError::of_the_song(text::get("load.no_notes", "Song has no notes.")));
    }
    Ok(song)
}

/// What the text says, over what the catalog says.
pub fn with_usdb_text(song: &Song, text: &str) -> Song {
    let header = parse_header(text);
    let known = song.clone();
    Song {
        bpm: header.bpm.unwrap_or(known.bpm),
        gap_ms: header.gap_ms.unwrap_or(known.gap_ms),
        youtube_id: header.youtube_id.or(known.youtube_id),
        video_gap_sec: header.video_gap_sec,
        start_sec: header.start_sec,
        end_ms: header.end_ms,
        voice1: header.voice1,
        voice2: header.voice2,
        year: header.year.or(known.year),
        language: header.language.or(known.language),
        genre: header.genre.or(known.genre),
        edition: header.edition.or(known.edition),
        creator: header.creator.or(known.creator),
        comment: header.comment.or(known.comment),
        tags: header.tags.or(known.tags),
        notes: Some(parse_notes(text)),
        ..song.clone()
    }
}

/// The songs marked as not loadable are other ones.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct FailuresChanged;

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub song_id: String,
    /// The sentence the host saw.
    pub reason: String,
    /// Since 1970.
    pub at_ms: f64,
}

pub struct Failures {
    store: SqliteLoadFailureStore,
    by_song: Mutex<HashMap<String, LoadFailure>>,
}

impl Failures {
    pub fn open(store: SqliteLoadFailureStore) -> Self {
        let all = store.all().unwrap_or_else(|e| {
            log::warn!("The songs that failed to load are not known: {e}");
            Vec::new()
        });
        Self { store, by_song: Mutex::new(all.into_iter().map(|f| (f.song_id.clone(), f)).collect()) }
    }

    /// Of these songs. A mark for an older version of a song is dropped here.
    pub fn of(&self, songs: &[Song]) -> Vec<Failure> {
        let mut by_song = lock(&self.by_song);
        if by_song.is_empty() {
            return Vec::new();
        }
        let mut failures = Vec::new();
        for song in songs {
            let Some(failure) = by_song.get(&song.id) else { continue };
            if failure.applies_to(song, last_write_utc) {
                let at_ms = failure.at_utc.timestamp_millis() as f64;
                failures.push(Failure { song_id: song.id.clone(), reason: failure.reason.clone(), at_ms });
            } else {
                log::info!("{}: changed since it failed to load, the mark is gone", song.id);
                by_song.remove(&song.id);
                self.forget(&song.id);
            }
        }
        failures
    }

    /// `song`: as the library knows it.
    pub fn failed(&self, song: &Song, reason: &str) {
        let fingerprint = LoadFailure::fingerprint_of(song, last_write_utc);
        let failure = LoadFailure { song_id: song.id.clone(), reason: reason.into(), at_utc: Utc::now(), fingerprint };
        if let Err(e) = self.store.save(&failure) {
            log::warn!("That {} failed to load could not be stored: {e}", song.id);
        }
        lock(&self.by_song).insert(song.id.clone(), failure);
    }

    /// True: it had a mark.
    pub fn loaded(&self, song: &Song) -> bool {
        let had = lock(&self.by_song).remove(&song.id).is_some();
        if had {
            self.forget(&song.id);
        }
        had
    }

    fn forget(&self, song_id: &str) {
        if let Err(e) = self.store.remove(song_id) {
            log::warn!("The mark of {song_id} could not be removed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use uk_store::{Database, parse_chart};

    use super::*;

    fn chart(folder: &Path, more: &str) -> Song {
        let path = folder.join("song.txt");
        std::fs::write(&path, format!("#TITLE:Song\n#ARTIST:Artist\n#MP3:song.mp3\n#BPM:300\n#GAP:1000\n{more}E\n")).unwrap();
        parse_chart("a", &path).unwrap().unwrap()
    }

    #[test]
    fn only_a_song_with_sound_and_notes_is_loaded() {
        let folder = tempfile::tempdir().unwrap();
        let song = chart(folder.path(), ": 0 4 0 One\n");
        let missing = checked(&song).unwrap_err();
        assert!(missing.is_of_the_song && missing.message.contains("song.mp3"), "{missing:?}");
        std::fs::write(folder.path().join("song.mp3"), "x").unwrap();
        assert_eq!(checked(&song).unwrap().notes.unwrap().len(), 1);
        assert!(checked(&chart(folder.path(), "")).unwrap_err().is_of_the_song);
    }

    #[test]
    fn the_text_of_a_usdb_song_completes_what_the_catalog_says() {
        let song = Song { title: "A".into(), genre: Some("Pop".into()), year: Some(1999), ..Song::default() };
        let text = "#TITLE:B\n#BPM:240\n#GAP:500\n#YEAR:2001\n#VIDEO:v=dQw4w9WgXcQ,co=x.jpg\n#P1:Anna\n: 0 4 0 One\nE";
        let full = with_usdb_text(&song, text);
        assert_eq!((full.title.as_str(), full.year, full.genre.as_deref()), ("A", Some(2001), Some("Pop")));
        assert_eq!((full.bpm, full.gap_ms, full.voice1.as_deref()), (240.0, 500.0, Some("Anna")));
        assert!(full.has_youtube() && full.notes.is_some());
    }

    #[test]
    fn a_mark_stays_until_the_song_changes_or_loads() {
        let folder = tempfile::tempdir().unwrap();
        let open = || Failures::open(SqliteLoadFailureStore::new(Arc::new(Database::open(&folder.path().join("db")).unwrap())));
        let song = Song { id: "usdb::1".into(), usdb_id: Some(1), usdb_mtime: Some(5), ..Song::default() };
        open().failed(&song, "no link");
        let failures = open();
        assert_eq!(failures.of(std::slice::from_ref(&song))[0].reason, "no link");
        let fixed = Song { usdb_mtime: Some(6), ..song.clone() };
        assert!(failures.of(&[fixed]).is_empty() && open().of(std::slice::from_ref(&song)).is_empty());

        failures.failed(&song, "again");
        assert!(failures.loaded(&song) && !failures.loaded(&song));
        assert!(open().of(&[song]).is_empty());
    }
}
