use std::io;
use std::path::Path;

use chrono::{DateTime, Utc};
use uk_core::songs::ultrastar_parser::{parse_header, parse_notes, parse_song};
use uk_core::songs::{FileExistence, Song, chart_text};

/// The engine writes the id of its session into each song folder it makes.
pub(crate) const CREATOR_SESSION_FILE: &str = ".ultrastar-creator";

/// A chart's text, whatever its encoding and line ends.
pub fn read_chart(path: &Path) -> io::Result<String> {
    Ok(chart_text::decode(&std::fs::read(path)?))
}

/// The library row of a chart: its headers and the Creator session of its folder, without what the library does not store
/// ([`with_notes`]). `None`: not a song (other text files lie in song folders too).
pub fn parse_chart(source_id: &str, path: &Path) -> io::Result<Option<Song>> {
    let text = read_chart(path)?;
    let song = parse_song(&path.to_string_lossy(), source_id, &text);
    let creator_session = path.parent().and_then(creator_session_of);
    Ok(song.map(|song| Song { creator_session, voice1: None, voice2: None, comment: None, ..song }))
}

fn creator_session_of(folder: &Path) -> Option<String> {
    let id = std::fs::read_to_string(folder.join(CREATOR_SESSION_FILE)).ok()?;
    Some(id.trim().to_owned()).filter(|id| !id.is_empty())
}

/// The song with its notes, read from the chart, and with the headers the library does not store (duet singers,
/// comment). Songs without a chart on disk stay as they are.
pub fn with_notes(song: &Song) -> io::Result<Song> {
    let mut song = song.clone();
    let Some(path) = song.txt_path.as_deref().filter(|_| song.notes.is_none()) else { return Ok(song) };
    let text = read_chart(Path::new(path))?;
    let header = parse_header(&text);
    song.notes = Some(parse_notes(&text));
    song.voice1 = song.voice1.or(header.voice1);
    song.voice2 = song.voice2.or(header.voice2);
    song.comment = song.comment.or(header.comment);
    Ok(song)
}

/// When a file was last written — for [`LoadFailure::fingerprint_of`](uk_core::songs::LoadFailure::fingerprint_of).
pub fn last_write_utc(path: &str) -> Option<DateTime<Utc>> {
    let file = std::fs::metadata(path).ok().filter(|file| file.is_file())?;
    file.modified().ok().map(DateTime::from)
}

/// The real file system for `uk-core`'s song checks.
pub struct DiskFiles;

impl FileExistence for DiskFiles {
    fn exists(&self, path: &str) -> bool {
        Path::new(path).is_file()
    }

    fn read_text(&self, path: &str) -> Option<String> {
        read_chart(Path::new(path)).ok()
    }
}
