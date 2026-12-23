use serde::{Deserialize, Serialize};

use super::song_search::SearchKeyCache;
use super::value_list;

/// UltraStar note kinds. The character is the first token of a note line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NoteType {
    /// `:`
    Normal,
    /// `*` — double points.
    Golden,
    /// `F` — no pitch check, no points.
    Freestyle,
    /// `R` — any sound scores.
    Rap,
    /// `G` — rap with double points.
    RapGolden,
}

/// One syllable. Beats may be negative (notes before `#GAP`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    #[serde(rename = "type")]
    pub note_type: NoteType,
    pub start_beat: i32,
    pub length_beats: i32,
    /// UltraStar pitch: C4 = 0.
    pub us_pitch: i32,
    /// With its leading and trailing spaces: they mark the word boundaries.
    pub syllable: String,
}

impl Note {
    pub fn new(note_type: NoteType, start_beat: i32, length_beats: i32, us_pitch: i32, syllable: impl Into<String>) -> Self {
        Self { note_type, start_beat, length_beats, us_pitch, syllable: syllable.into() }
    }

    /// Exclusive: the first beat after the note.
    pub fn end_beat(&self) -> i32 {
        self.start_beat.saturating_add(self.length_beats)
    }

    pub fn is_rap(&self) -> bool {
        matches!(self.note_type, NoteType::Rap | NoteType::RapGolden)
    }

    pub fn is_golden(&self) -> bool {
        matches!(self.note_type, NoteType::Golden | NoteType::RapGolden)
    }

    pub fn is_scorable(&self) -> bool {
        self.note_type != NoteType::Freestyle
    }
}

/// A phrase (between two `-` line breaks). Rendered as one lyrics line / one note-lane page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub start_beat: i32,
    pub notes: Vec<Note>,
}

impl LyricLine {
    pub fn new(start_beat: i32, notes: Vec<Note>) -> Self {
        Self { start_beat, notes }
    }

    /// Use this, not `start_beat`, as the lower bound: the first line's `start_beat` is 0 regardless of its notes.
    pub fn first_note_beat(&self) -> i32 {
        self.notes.first().map_or(self.start_beat, |n| n.start_beat)
    }

    pub fn end_beat(&self) -> i32 {
        self.notes.last().map_or(self.start_beat, Note::end_beat)
    }
}

/// All phrases of one voice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteTrack {
    /// 0 for P1, 1 for P2 (duets).
    pub player: i32,
    pub lines: Vec<LyricLine>,
}

impl NoteTrack {
    pub fn new(player: i32, lines: Vec<LyricLine>) -> Self {
        Self { player, lines }
    }

    pub fn all_notes(&self) -> impl Iterator<Item = &Note> {
        self.lines.iter().flat_map(|l| &l.notes)
    }
}

/// A song from any source, normalised. Paths are absolute. `notes` is loaded on demand (library scans only parse the
/// header).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    /// Stable id: `{source_id}::{txt_path}` for local songs, `usdb::{id}` for USDB.
    pub id: String,
    pub source_id: String,

    pub title: String,
    pub artist: String,
    /// UltraStar BPM as written in the file (quarter-beats; real beats/min = 4×).
    pub bpm: f64,
    /// `#GAP` — audio time of beat 0.
    #[serde(default)]
    pub gap_ms: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator: Option<String>,
    /// Duet singers named in the file, for "Voice 1 — Bradley Cooper".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice1: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice2: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// `#TAGS`: the host's own keywords ("Christmas, Party"), split with [`value_list::TAG_SEPARATORS`]. The entry
    /// [`Song::DRAFT_TAG`] is reserved: the chart was generated and nobody checked it yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub txt_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_path: Option<String>,
    /// `#VOCALS` — optional vocal stem, distinct from the full `#MP3` mix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vocals_path: Option<String>,
    /// `#INSTRUMENTAL` — optional backing track without vocals.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instrumental_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_path: Option<String>,
    #[serde(rename = "youTubeId", skip_serializing_if = "Option::is_none")]
    pub youtube_id: Option<String>,

    /// `#VIDEOGAP` (may be fractional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_gap_sec: Option<f64>,
    /// `#START`, in seconds as in the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_sec: Option<f64>,
    /// `#END`, in milliseconds as in the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_ms: Option<f64>,

    /// The Creator session that made this song's folder (its `.ultimate-karaoke` file): the song can be opened for
    /// editing with everything the engine kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator_session: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<NoteTrack>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub usdb_id: Option<i32>,
    /// Two voices (UltraStar duet): a `P2` line in the notes of a local file, or `[DUET]` in a USDB title (USDB's
    /// convention — known before the txt is fetched).
    #[serde(default)]
    pub is_duet: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usdb_views: Option<i32>,
    /// When the song last changed on USDB (Unix seconds, from the catalog). Newer than a cached text → refetch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usdb_mtime: Option<i64>,

    /// Title and artist prepared for the search, filled in by the first search.
    #[serde(skip)]
    pub search_key: SearchKeyCache,
}

impl Song {
    /// The full part description from the chart. The view localizes unnamed parts.
    pub fn voice_name(&self, voice: usize) -> Option<&str> {
        match voice {
            0 => self.voice1.as_deref(),
            1 => self.voice2.as_deref(),
            _ => None,
        }
        .filter(|name| !name.trim().is_empty())
    }

    /// The reserved `tags` entry of an automatically generated chart (any case).
    pub const DRAFT_TAG: &str = "Draft";

    /// A generated chart: singable, but notes and timing may be off.
    pub fn is_draft(&self) -> bool {
        value_list::contains(self.tags.as_deref(), Self::DRAFT_TAG, value_list::TAG_SEPARATORS)
    }

    /// The first year of its decade: 1980 for 1984. `None` without a year, or with one that cannot be meant.
    pub fn decade(&self) -> Option<i32> {
        self.year.filter(|year| (1000..=9999).contains(year)).map(|year| year / 10 * 10)
    }

    /// Popularity 0–4 from USDB views (100/500/1000/2000+); `None` for local songs. USDB's own rating column is not
    /// used: the song list renders it as images, so the scraper only sees 0.
    pub fn stars(&self) -> Option<i32> {
        self.usdb_views.map(|views| match views {
            2000.. => 4,
            1000.. => 3,
            500.. => 2,
            100.. => 1,
            _ => 0,
        })
    }

    pub fn has_local_audio(&self) -> bool {
        is_set(&self.audio_path) || is_set(&self.vocals_path)
    }

    pub fn has_vocal_stem(&self) -> bool {
        is_set(&self.vocals_path)
    }

    pub fn has_instrumental(&self) -> bool {
        is_set(&self.instrumental_path)
    }

    pub fn has_local_video(&self) -> bool {
        is_set(&self.video_path)
    }

    pub fn has_youtube(&self) -> bool {
        is_set(&self.youtube_id)
    }

    /// YouTube is the only audio source → needs internet.
    pub fn requires_internet(&self) -> bool {
        self.has_youtube() && !self.has_local_audio() && !self.has_local_video()
    }
}

fn is_set(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|v| !v.is_empty())
}
