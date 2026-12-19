//! UltraStar `.txt` parser. Header and notes are separate passes: library scans need the header only, notes are parsed
//! when a song is loaded. Takes a file's text as [`chart_text::decode`](super::chart_text::decode) gives it.

use std::path::Path;

use super::{LyricLine, Note, NoteTrack, NoteType, Song, youtube_id};
use crate::casing::{case_key, starts_with_ignore_case};

/// Raw header tags of a `.txt`, before path resolution.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SongHeader {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub bpm: Option<f64>,
    pub gap_ms: Option<f64>,
    pub mp3: Option<String>,
    pub vocals: Option<String>,
    pub instrumental: Option<String>,
    pub cover: Option<String>,
    pub background: Option<String>,
    pub video: Option<String>,
    pub youtube_id: Option<String>,
    pub video_gap_sec: Option<f64>,
    pub start_sec: Option<f64>,
    pub end_ms: Option<f64>,
    /// `#PREVIEWSTART`: where a preview of the song starts, seconds into its audio (as UltraStar Deluxe reads it).
    pub preview_start_sec: Option<f64>,
    /// `#MEDLEYSTARTBEAT`: the beat where the part made for medleys starts, usually the chorus.
    pub medley_start_beat: Option<i32>,
    pub year: Option<i32>,
    pub language: Option<String>,
    pub genre: Option<String>,
    pub edition: Option<String>,
    pub creator: Option<String>,
    pub comment: Option<String>,
    /// `#TAGS` (format 1.1.0): a comma list of keywords; see [`Song::tags`].
    pub tags: Option<String>,
    /// `#RELATIVE:yes` — legacy relative beat numbering. Detected, not supported.
    pub relative: bool,
    /// Duet singers: `#P1:` / `#P2:`, older `#DUETSINGERP1:`, or USDB's `p1=` / `p2=` in `#VIDEO`.
    pub voice1: Option<String>,
    pub voice2: Option<String>,
}

/// DJ's list, and "divx": AVI files under their codec's name, which two of the owner's charts name (not in DJ).
const VIDEO_EXTENSIONS: [&str; 11] = ["mp4", "m4v", "webm", "mov", "mpg", "mpeg", "avi", "mkv", "wmv", "flv", "divx"];

const DEFAULT_BPM: f64 = 120.0;

/// The header ends at the first line that is not a tag.
pub fn parse_header(text: &str) -> SongHeader {
    let mut h = SongHeader::default();
    for raw in text.split('\n') {
        let Some(tag) = raw.trim().strip_prefix('#') else { break };
        let Some((key, value)) = tag.split_once(':') else { continue };
        let value = value.trim();
        let text = || Some(value.to_owned());
        match case_key(key.trim()).as_str() {
            "TITLE" => h.title = text(),
            "ARTIST" => h.artist = text(),
            "BPM" => h.bpm = number(value),
            "GAP" => h.gap_ms = number(value),
            "MP3" | "AUDIO" => h.mp3 = text(),
            "VOCALS" => h.vocals = text(),
            "INSTRUMENTAL" => h.instrumental = text(),
            "COVER" => h.cover = text(),
            "BACKGROUND" => h.background = text(),
            "VIDEO" => {
                // May be a local file or a YouTube URL/id.
                match youtube_id::try_extract(value) {
                    Some(id) => h.youtube_id = Some(id.to_owned()),
                    None => h.video = text(),
                }
                read_video_singers(&mut h, value);
            }
            "P1" | "DUETSINGERP1" => h.voice1 = text(),
            "P2" | "DUETSINGERP2" => h.voice2 = text(),
            "YOUTUBE" => h.youtube_id = Some(youtube_id::try_extract(value).unwrap_or(value).to_owned()),
            "VIDEOGAP" => h.video_gap_sec = number(value),
            "START" => h.start_sec = number(value),
            "END" => h.end_ms = number(value),
            "PREVIEWSTART" => h.preview_start_sec = number(value),
            "MEDLEYSTARTBEAT" => h.medley_start_beat = number_field(value),
            "YEAR" => h.year = value.parse().ok(),
            "LANGUAGE" => h.language = text(),
            "GENRE" => h.genre = text(),
            "EDITION" => h.edition = text(),
            "CREATOR" | "AUTHOR" => h.creator = text(),
            "COMMENT" => h.comment = text(),
            "TAGS" => h.tags = text(),
            "RELATIVE" => h.relative = value.eq_ignore_ascii_case("yes"),
            _ => {}
        }
    }

    h
}

/// USDB writes duet singers into `#VIDEO`'s key-value list: "v=…,co=…,p1=Bradley Cooper,p2=Lady Gaga".
fn read_video_singers(h: &mut SongHeader, video: &str) {
    for part in video.split(',').map(str::trim) {
        if h.voice1.is_none() && starts_with_ignore_case(part, "p1=") {
            h.voice1 = Some(part[3..].trim().to_owned());
        } else if h.voice2.is_none() && starts_with_ignore_case(part, "p2=") {
            h.voice2 = Some(part[3..].trim().to_owned());
        }
    }
}

/// Parses the note body into tracks. Syllables keep leading and trailing spaces — UltraStar encodes word boundaries
/// with them.
pub fn parse_notes(text: &str) -> Vec<NoteTrack> {
    let mut body = NoteBody::default();
    for raw in text.split('\n') {
        let line = raw.trim();
        match line {
            "P1" | "P 1" => body.start_voice(0),
            "P2" | "P 2" => body.start_voice(1),
            "E" => break,
            _ => {}
        }

        let note_type = match line.chars().next() {
            Some(':') => NoteType::Normal,
            Some('*') => NoteType::Golden,
            Some('F') => NoteType::Freestyle,
            Some('R') => NoteType::Rap,
            Some('G') => NoteType::RapGolden,
            Some('-') => {
                body.end_line();
                if let Some(beat) = line[1..].trim().split(' ').next().and_then(number_field) {
                    body.line_start_beat = beat;
                }
                continue;
            }
            _ => continue,
        };
        body.notes.extend(parse_note(note_type, raw.trim_end_matches('\r')));
    }

    body.end_voice();
    body.tracks
}

#[derive(Default)]
struct NoteBody {
    tracks: Vec<NoteTrack>,
    lines: Vec<LyricLine>,
    notes: Vec<Note>,
    player: i32,
    line_start_beat: i32,
}

impl NoteBody {
    fn end_line(&mut self) {
        if !self.notes.is_empty() {
            self.lines.push(LyricLine::new(self.line_start_beat, std::mem::take(&mut self.notes)));
        }
    }

    fn end_voice(&mut self) {
        self.end_line();
        if !self.lines.is_empty() {
            self.tracks.push(NoteTrack::new(self.player, std::mem::take(&mut self.lines)));
        }
    }

    fn start_voice(&mut self, player: i32) {
        self.end_voice();
        self.player = player;
        self.line_start_beat = 0;
    }
}

/// The first four fields may be separated by runs of spaces and tabs, but the syllable starts right after ONE
/// separator and keeps any further spaces.
fn parse_note(note_type: NoteType, line: &str) -> Option<Note> {
    let mut rest = line.trim_start_matches(SEPARATORS);
    let type_char = rest.chars().next()?;
    rest = &rest[type_char.len_utf8()..];
    // "F:" / "R:" / "G:" — some editors put a colon after the type letter; it is not part of the start beat.
    if type_char != ':' {
        rest = rest.strip_prefix(':').unwrap_or(rest);
    }

    let start_beat = next_number(&mut rest)?;
    let length_beats = next_number(&mut rest)?;
    let us_pitch = next_number(&mut rest)?;
    let syllable = rest.strip_prefix(SEPARATORS).unwrap_or(rest);
    Some(Note::new(note_type, start_beat, length_beats, us_pitch, syllable))
}

const SEPARATORS: [char; 2] = [' ', '\t'];

fn next_number(rest: &mut &str) -> Option<i32> {
    let field = rest.trim_start_matches(SEPARATORS);
    let end = field.find(SEPARATORS).unwrap_or(field.len());
    *rest = &field[end..];
    number_field(&field[..end])
}

/// A whole number, with the white space .NET allows around it: a no-break space makes it invalid, unlike in `trim`.
fn number_field(field: &str) -> Option<i32> {
    field.trim_matches([' ', '\t', '\n', '\u{0b}', '\u{0c}', '\r']).parse().ok()
}

/// A second voice: a line that is just "P2" (or "P 2"). Cheap — the scan reads the file anyway.
pub fn has_two_voices(text: &str) -> bool {
    const LINE_ENDS: [char; 6] = ['\r', '\n', '\u{0c}', '\u{85}', '\u{2028}', '\u{2029}'];
    text.split(LINE_ENDS).any(|line| matches!(line.trim(), "P2" | "P 2"))
}

/// Header → [`Song`] with sibling paths resolved. `None` when title or artist is missing.
pub fn parse_song(txt_path: &str, source_id: &str, text: &str) -> Option<Song> {
    let h = parse_header(text);
    let title = h.title.filter(|t| !t.trim().is_empty())?;
    let artist = h.artist.filter(|a| !a.trim().is_empty())?;

    let folder = Path::new(txt_path).parent().unwrap_or(Path::new(""));
    let sibling =
        |file: Option<String>| file.filter(|f| !f.trim().is_empty()).map(|f| folder.join(f).to_string_lossy().into_owned());

    Some(Song {
        id: format!("{source_id}::{txt_path}"),
        source_id: source_id.to_owned(),
        title,
        artist,
        bpm: h.bpm.unwrap_or(DEFAULT_BPM),
        gap_ms: h.gap_ms.unwrap_or(0.0),
        year: h.year,
        language: h.language,
        genre: h.genre,
        edition: h.edition,
        creator: h.creator,
        comment: h.comment,
        tags: h.tags,
        voice1: h.voice1,
        voice2: h.voice2,
        is_duet: has_two_voices(text),
        txt_path: Some(txt_path.to_owned()),
        audio_path: sibling(h.mp3),
        vocals_path: sibling(h.vocals),
        instrumental_path: sibling(h.instrumental),
        cover_path: sibling(h.cover),
        background_path: sibling(h.background),
        video_path: sibling(h.video.filter(|v| is_video_file(v))),
        youtube_id: h.youtube_id,
        video_gap_sec: h.video_gap_sec,
        start_sec: h.start_sec,
        end_ms: h.end_ms,
        ..Song::default()
    })
}

fn is_video_file(file: &str) -> bool {
    file.rsplit_once('.').is_some_and(|(_, extension)| VIDEO_EXTENSIONS.iter().any(|e| extension.eq_ignore_ascii_case(e)))
}

/// Tolerates both "," and "." decimal separators (files come from every locale).
fn number(value: &str) -> Option<f64> {
    value.replace(',', ".").parse().ok().filter(|n: &f64| n.is_finite())
}
