use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use uk_core::eq_ignore_case;
use uk_core::songs::ultrastar_parser::{parse_header, parse_notes, parse_song};
use uk_core::songs::{FileExistence, Song, chart_text};

/// The engine writes the id of its session into each song folder it makes, in a file of the first name. Folders made before
/// 2026-12-24 have it under the second, and keep it.
pub(crate) const CREATOR_SESSION_FILES: [&str; 2] = [".ultimate-karaoke", ".ultrastar-creator"];

/// A chart's text, whatever its encoding and line ends.
pub fn read_chart(path: &Path) -> io::Result<String> {
    Ok(chart_text::decode(&std::fs::read(path)?))
}

/// The library row of a chart: its headers, its files under their names on disk and the Creator session of its folder,
/// without what the library does not store ([`with_notes`]). `None`: not a song (other text files lie in song folders too).
pub fn parse_chart(source_id: &str, path: &Path) -> io::Result<Option<Song>> {
    let text = read_chart(path)?;
    let song = parse_song(&path.to_string_lossy(), source_id, &text);
    let creator_session = path.parent().and_then(creator_session_of);
    let mut song = song.map(|song| Song { creator_session, comment: None, ..song });
    for file in song.iter_mut().flat_map(files_of) {
        if let Some(there) = in_another_case(Path::new(file.as_str()), path) {
            *file = there.to_string_lossy().into_owned();
        }
    }

    Ok(song)
}

/// A file the chart names is not there, under any name that could be meant.
pub(crate) fn misses_a_file(song: &Song) -> bool {
    files_of(&mut song.clone()).any(|file| !Path::new(file.as_str()).is_file())
}

fn files_of(song: &mut Song) -> impl Iterator<Item = &mut String> {
    let sound = [&mut song.audio_path, &mut song.vocals_path, &mut song.instrumental_path];
    let pictures = [&mut song.video_path, &mut song.cover_path, &mut song.background_path];
    sound.into_iter().chain(pictures).flatten()
}

/// Windows and macOS find "Song.MP3" for a chart that says "Song.mp3"; Linux does not. The one file beside the chart whose
/// name differs only in case, if the file itself is not there. With two of them nobody knows which is meant: `None`.
fn in_another_case(file: &Path, chart: &Path) -> Option<PathBuf> {
    let folder = chart.parent().filter(|folder| file.parent() == Some(folder))?;
    let name = file.file_name()?.to_str()?;
    if file.is_file() {
        return None;
    }

    let entries = std::fs::read_dir(folder).ok()?.flatten();
    let same = entries.filter(|entry| entry.file_name().to_str().is_some_and(|other| eq_ignore_case(other, name)));
    let mut files = same.map(|entry| entry.path()).filter(|path| path.is_file());
    files.next().filter(|_| files.next().is_none())
}

fn creator_session_of(folder: &Path) -> Option<String> {
    let id = CREATOR_SESSION_FILES.iter().find_map(|name| std::fs::read_to_string(folder.join(name)).ok())?;
    Some(id.trim().to_owned()).filter(|id| !id.is_empty())
}

/// The song with its notes, read from the chart, and the comment the library does not store.
/// Songs without a chart on disk stay as they are.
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
