//! The Details popup and the pictures: what is read from a song's folder when the host asks for it.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;
use tauri::http;
use uk_core::localization::text;
use uk_core::songbook::ByteRange;
use uk_core::songbook::preview_clip::{self, PreviewStartReason};
use uk_core::songs::ultrastar_parser::parse_header;
use uk_core::songs::{FileExistence, Song, SongPicture, SongSummary, problems};
use uk_store::{DiskFiles, read_chart, with_notes};

use crate::library_view::SongRow;
use crate::loading::with_usdb_text;
use crate::usdb::Usdb;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Type)]
pub enum FileKind {
    Chart,
    Audio,
    Vocals,
    Instrumental,
    Video,
    Cover,
    Background,
}

/// A file the chart names.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct SongFile {
    pub kind: FileKind,
    pub name: String,
    pub exists: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Notes {
    pub singing_ends_sec: f64,
    pub is_duet: bool,
    pub phrases: u32,
    pub notes: u32,
    /// 0 to 1.
    pub golden_share: f64,
    pub rap_notes: u32,
    pub freestyle_notes: u32,
    pub lowest: Option<String>,
    pub highest: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SongDetails {
    /// What the chart says, which can be more than the library knows.
    pub song: SongRow,
    pub gap_ms: f64,
    pub video_gap_sec: Option<f64>,
    pub start_sec: Option<f64>,
    pub end_ms: Option<f64>,
    pub voice1: Option<String>,
    pub voice2: Option<String>,
    pub comment: Option<String>,
    pub usdb_id: Option<i32>,
    pub usdb_views: Option<i32>,
    pub youtube_id: Option<String>,
    pub has_picture: bool,
    /// Where the chorus begins, as the phones' previews find it. None: nothing to go by.
    pub chorus_sec: Option<f64>,
    pub notes: Option<Notes>,
    pub files: Vec<SongFile>,
    pub problems: Vec<String>,
    /// The whole chart. None: it could not be read or fetched.
    pub text: Option<String>,
    /// Why, as a sentence.
    pub text_error: Option<String>,
}

/// Waits for USDB if the song is from there and its text is not on this computer.
pub fn of(song: &Song, usdb: &Usdb) -> SongDetails {
    let Some(usdb_id) = song.usdb_id else { return of_local(song) };
    match usdb.song_text(usdb_id, song.usdb_mtime) {
        Ok(chart) => describe(&with_usdb_text(song, &chart), Some(chart), None),
        Err(_) if usdb.is_offline() => {
            let english = "Offline — the song text comes from USDB and could not be loaded.";
            describe(song, None, Some(text::get("details.offline_text", english)))
        }
        Err(e) => describe(song, None, Some(failed(&e))),
    }
}

fn failed(why: &str) -> String {
    text::format("details.text_failed", "The song text could not be loaded: {0}", &[why.into()])
}

fn of_local(song: &Song) -> SongDetails {
    let chart = song.txt_path.as_deref().and_then(|path| read_chart(Path::new(path)).ok());
    match with_notes(song) {
        Ok(song) => describe(&song, chart, None),
        Err(e) => describe(song, chart, Some(failed(&e.to_string()))),
    }
}

fn describe(read: &Song, text: Option<String>, text_error: Option<String>) -> SongDetails {
    let tracks = read.notes.as_deref();
    let files = [
        (FileKind::Chart, &read.txt_path),
        (FileKind::Audio, &read.audio_path),
        (FileKind::Vocals, &read.vocals_path),
        (FileKind::Instrumental, &read.instrumental_path),
        (FileKind::Video, &read.video_path),
        (FileKind::Cover, &read.cover_path),
        (FileKind::Background, &read.background_path),
    ];
    SongDetails {
        song: SongRow::from(read),
        gap_ms: read.gap_ms,
        video_gap_sec: read.video_gap_sec,
        start_sec: read.start_sec,
        end_ms: read.end_ms,
        voice1: read.voice1.clone(),
        voice2: read.voice2.clone(),
        comment: read.comment.clone(),
        usdb_id: read.usdb_id,
        usdb_views: read.usdb_views,
        youtube_id: read.youtube_id.clone(),
        has_picture: has_picture(read),
        chorus_sec: tracks.zip(text.as_deref()).and_then(|(tracks, text)| {
            let start = preview_clip::start(&parse_header(text), tracks);
            (start.reason != PreviewStartReason::SongStart).then_some(start.song_time_sec)
        }),
        notes: tracks.map(|tracks| {
            let summary = SongSummary::of(read, tracks);
            Notes {
                singing_ends_sec: summary.singing_ends_sec,
                is_duet: summary.is_duet(),
                phrases: summary.phrases as u32,
                notes: summary.notes as u32,
                golden_share: summary.golden_share,
                rap_notes: summary.rap_notes as u32,
                freestyle_notes: summary.freestyle_notes as u32,
                lowest: summary.lowest_note,
                highest: summary.highest_note,
            }
        }),
        files: files.into_iter().filter_map(|(kind, path)| file(kind, path.as_deref()?)).collect(),
        // Of a USDB song only its text can have problems
        problems: if text.is_none() && read.usdb_id.is_some() { Vec::new() } else { problems(read, tracks, &DiskFiles) },
        text,
        text_error,
    }
}

fn file(kind: FileKind, path: &str) -> Option<SongFile> {
    let name = Path::new(path).file_name()?.to_string_lossy().into_owned();
    Some(SongFile { kind, name, exists: path.contains("://") || DiskFiles.exists(path) })
}

/// Without asking YouTube: that its picture cannot be had shows only when the page asks for it.
fn has_picture(song: &Song) -> bool {
    SongPicture::candidates(song).iter().any(|picture| match picture {
        SongPicture::File(path) => DiskFiles.exists(path),
        SongPicture::YouTubeThumbnail(_) => true,
    })
}

/// The best picture of the song that can be had. `thumbnail` finds YouTube's picture of a video.
fn picture(song: &Song, thumbnail: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    SongPicture::candidates(song).into_iter().find_map(|picture| match picture {
        SongPicture::File(path) => DiskFiles.exists(&path).then(|| path.into()),
        SongPicture::YouTubeThumbnail(id) => thumbnail(&id),
    })
}

/// Answers `picture://localhost/<song id>`: the page asks by song and never sees a path.
pub fn serve_picture(song: Option<Song>, thumbnail: impl Fn(&str) -> Option<PathBuf>) -> http::Response<Vec<u8>> {
    serve_file(song.and_then(|song| picture(&song, thumbnail)))
}

/// Answers `picture://localhost/cover/<song id>`: the song's own cover and nothing in its place, so that the page can
/// draw its own where there is none.
pub fn serve_cover(song: Option<Song>) -> http::Response<Vec<u8>> {
    serve_file(song.and_then(|song| song.cover_path).filter(|path| DiskFiles.exists(path)))
}

pub fn serve_file(path: Option<impl AsRef<Path>>) -> http::Response<Vec<u8>> {
    let bytes = path.and_then(|path| std::fs::read(path).ok());
    let answer = http::Response::builder();
    let answer = match bytes {
        Some(bytes) => answer.header("Content-Type", image_type(&bytes)).header("Cache-Control", "no-cache").body(bytes),
        None => answer.status(404).body(Vec::new()),
    };
    answer.expect("a fixed answer is valid")
}

/// The most of a video in one answer; the page asks for the rest.
const VIDEO_PART: u64 = 1 << 20;

/// Answers `picture://localhost/video/<song id>`, in parts: the video the song's chart names, for the editor's silent
/// preview. Only out of the song's own folder, whatever the chart says.
pub fn serve_video(song: Option<Song>, range: Option<&str>) -> http::Response<Vec<u8>> {
    let refused = |status: u16| http::Response::builder().status(status).body(Vec::new()).expect("a fixed answer is valid");
    let Some(path) = song.as_ref().and_then(own_video) else { return refused(404) };
    match video_part(&path, range) {
        Ok(part) => part.unwrap_or_else(|| refused(416)),
        Err(_) => refused(404),
    }
}

fn own_video(song: &Song) -> Option<PathBuf> {
    let folder = Path::new(song.txt_path.as_deref()?).parent()?.canonicalize().ok()?;
    let video = Path::new(song.video_path.as_deref()?).canonicalize().ok()?;
    (video.starts_with(folder) && video.is_file()).then_some(video)
}

/// `None`: the file has no such range.
fn video_part(path: &Path, range: Option<&str>) -> std::io::Result<Option<http::Response<Vec<u8>>>> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let Some(asked) = ByteRange::parse(range, length) else { return Ok(None) };
    let count = if asked.is_partial { asked.count().min(VIDEO_PART) } else { asked.count() };
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(asked.from))?;
    file.take(count).read_to_end(&mut bytes)?;
    let answer = http::Response::builder()
        .header("Content-Type", video_type(path))
        .header("Accept-Ranges", "bytes")
        .header("Cache-Control", "no-cache");
    let answer = if asked.is_partial {
        answer.status(206).header("Content-Range", format!("bytes {}-{}/{length}", asked.from, asked.from + count - 1))
    } else {
        answer
    };
    Ok(Some(answer.body(bytes).expect("digits are a header")))
}

fn video_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase().as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "mpg" | "mpeg" => "video/mpeg",
        "avi" | "divx" => "video/x-msvideo",
        _ => "application/octet-stream",
    }
}

/// By its first bytes: covers with a wrong ending are common.
fn image_type(bytes: &[u8]) -> &'static str {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, ..] => "image/jpeg",
        [b'G', b'I', b'F', ..] => "image/gif",
        [b'B', b'M', ..] => "image/bmp",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(folder: &Path) -> Song {
        let chart = folder.join("song.txt");
        let text = "#TITLE:Song\n#ARTIST:Artist\n#LANGUAGE:English\n#MP3:song.mp3\n#COVER:cover.jpg\n#BPM:300\n#GAP:1000\n\
                    : 0 4 0 One\n* 4 4 12 two\n- 10\n: 12 4 2 three\nE\n";
        std::fs::write(&chart, text).unwrap();
        uk_store::parse_chart("a", &chart).unwrap().unwrap()
    }

    #[test]
    fn reads_notes_files_and_problems() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("song.mp3"), "x").unwrap();
        let details = of_local(&song(folder.path()));
        let notes = details.notes.unwrap();
        assert_eq!(
            (notes.phrases, notes.notes, notes.lowest.as_deref(), notes.highest.as_deref()),
            (2, 3, Some("C4"), Some("C5"))
        );
        assert_eq!(details.files.iter().map(|f| f.exists).collect::<Vec<_>>(), [true, true, false]);
        assert_eq!(details.problems, ["Cover not found: cover.jpg"]);
        assert!(!details.has_picture);
        assert!(details.text.unwrap().contains("* 4 4 12 two"));
    }

    #[test]
    fn a_chart_that_is_gone_is_told() {
        let folder = tempfile::tempdir().unwrap();
        let song = song(folder.path());
        std::fs::remove_file(folder.path().join("song.txt")).unwrap();
        let details = of_local(&song);
        assert!(details.text.is_none() && details.text_error.is_some() && details.notes.is_none());
    }

    #[test]
    fn pictures_are_served_by_song() {
        let folder = tempfile::tempdir().unwrap();
        let song = song(folder.path());
        let offline = |_: &str| None;
        assert_eq!(serve_picture(Some(song.clone()), offline).status(), 404);
        let of_the_video = folder.path().join("video.jpg");
        std::fs::write(&of_the_video, [0xff, 0xd8, 1]).unwrap();
        let on_youtube = Song { youtube_id: Some("abc".into()), ..song.clone() };
        assert!(has_picture(&on_youtube));
        assert_eq!(serve_picture(Some(on_youtube.clone()), offline).status(), 404);
        let answer = serve_picture(Some(on_youtube), |id| (id == "abc").then(|| of_the_video.clone()));
        assert_eq!(answer.headers()["Content-Type"].to_str().unwrap(), "image/jpeg");
        std::fs::write(folder.path().join("cover.jpg"), [0x89, b'P', b'N', b'G', 1]).unwrap();
        let answer = serve_picture(Some(song), offline);
        assert_eq!((answer.status().as_u16(), answer.headers()["Content-Type"].to_str().unwrap()), (200, "image/png"));
        assert_eq!(serve_picture(None, offline).status(), 404);
    }

    #[test]
    fn a_cover_is_served_only_where_the_song_has_one() {
        let folder = tempfile::tempdir().unwrap();
        let song = song(folder.path());
        std::fs::write(folder.path().join("video.jpg"), [0xff, 0xd8, 1]).unwrap();
        let on_youtube = Song { youtube_id: Some("abc".into()), ..song.clone() };
        assert_eq!(serve_cover(Some(on_youtube)).status(), 404);
        std::fs::write(folder.path().join("cover.jpg"), [0x89, b'P', b'N', b'G', 1]).unwrap();
        assert_eq!(serve_cover(Some(song)).status(), 200);
        assert_eq!(serve_cover(None).status(), 404);
    }

    #[test]
    fn a_video_is_served_in_parts_and_only_from_the_songs_folder() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("song");
        std::fs::create_dir(&folder).unwrap();
        let song = song(&folder);
        let named = |name: &str| Some(Song { video_path: Some(folder.join(name).to_string_lossy().into()), ..song.clone() });
        let bytes: Vec<u8> = (0..VIDEO_PART + 10).map(|i| i as u8).collect();
        std::fs::write(folder.join("video.mp4"), &bytes).unwrap();
        std::fs::write(root.path().join("other.mp4"), "private").unwrap();

        let part = serve_video(named("video.mp4"), Some("bytes=3-6"));
        assert_eq!((part.status().as_u16(), part.body().as_slice()), (206, &bytes[3..7]));
        assert_eq!(part.headers()["Content-Range"].to_str().unwrap(), format!("bytes 3-6/{}", bytes.len()));
        assert_eq!(part.headers()["Content-Type"].to_str().unwrap(), "video/mp4");
        assert_eq!(serve_video(named("video.mp4"), Some("bytes=0-")).body().len() as u64, VIDEO_PART);
        assert_eq!(serve_video(named("video.mp4"), None).body(), &bytes);
        assert_eq!(serve_video(named("video.mp4"), Some("bytes=99999999-")).status(), 416);

        assert_eq!(serve_video(named("../other.mp4"), None).status(), 404);
        assert_eq!(serve_video(named("gone.mp4"), None).status(), 404);
        assert_eq!(serve_video(Some(song.clone()), None).status(), 404);
        assert_eq!(serve_video(None, None).status(), 404);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.path().join("other.mp4"), folder.join("link.mp4")).unwrap();
            assert_eq!(serve_video(named("link.mp4"), None).status(), 404);
        }
    }
}
