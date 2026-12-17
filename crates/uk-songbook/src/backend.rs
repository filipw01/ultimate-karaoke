use std::collections::HashMap;
use std::fmt;
use std::future::Future;

use serde::Serialize;
use uk_core::game::{Difficulty, LyricsHiding};
use uk_core::playback::PlaybackState;
use uk_core::songbook::{Refusal, SongbookCatalog};
use uk_core::songs::Song;

use crate::{DjCommand, PhoneAudioSource};

/// What the server needs from the app. Called from the server's tasks, several at once.
pub trait SongbookBackend: Send + Sync + 'static {
    /// Changes whenever [`catalog`](Self::catalog) would; see [`LibraryVersion`](crate::LibraryVersion).
    fn library_version(&self) -> u64;

    /// What guests can ask for now, for the phones to search and filter themselves. Called on a thread that may block,
    /// once per version.
    fn catalog(&self) -> SongbookCatalog;

    /// `client_id`: the phone's random id, for its own requests.
    fn guest_state(&self, client_id: Option<&str>) -> impl Future<Output = GuestState> + Send;

    fn request(&self, song_id: &str, guest: &str, client_id: &str) -> impl Future<Output = Result<(), GuestRefusal>> + Send;

    /// Takes back the phone's own request while the DJ has not decided. `false`: too late, or not theirs.
    fn cancel(&self, request_id: &str, client_id: &str) -> impl Future<Output = bool> + Send;

    /// The song's sound for listening on the phone. `None`: no such song, or no sound to be had.
    fn phone_audio(&self, song_id: &str) -> impl Future<Output = Option<PhoneAudioSource>> + Send;

    /// The room's background music, which guests may switch and skip too.
    fn change_background(&self, action: BackgroundAction) -> impl Future<Output = ()> + Send;

    fn dj_state(&self) -> impl Future<Output = DjState> + Send;

    /// Runs what the DJ tapped on the phone. Values are in range; whether the moment allows it is for the app to say.
    fn dj_command(&self, command: DjCommand) -> impl Future<Output = Result<(), DjRefused>> + Send;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundAction {
    Enable,
    Disable,
    Skip,
}

/// A song in "now playing" and the queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestSong {
    pub id: String,
    pub artist: String,
    pub title: String,
    pub year: Option<i32>,
    pub language: Option<String>,
    /// The name of its source.
    pub source: String,
}

impl GuestSong {
    pub fn new(song: &Song, source: impl Into<String>) -> Self {
        Self {
            id: song.id.clone(),
            artist: song.artist.clone(),
            title: song.title.clone(),
            year: song.year,
            language: song.language.clone(),
            source: source.into(),
        }
    }
}

/// One of the phone's own requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyRequest {
    pub id: String,
    pub song_id: String,
    pub title: String,
    pub artist: String,
    /// A code the page words in the phone's language: "waiting", "queue|2", "upnext", "onstage_now", "sung", "declined".
    pub status: String,
    pub can_cancel: bool,
}

/// What guests' phones ask for every five seconds. The songbook adds what it knows itself: the library's version, whether
/// requests are taken, the session, and whether the DJ page is open.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestState {
    /// Only while it is sung.
    pub now_playing: Option<GuestSong>,
    /// The next five.
    pub queue: Vec<GuestSong>,
    pub song_count: usize,
    /// The newest first; see [`RequestDesk::mine`](crate::RequestDesk::mine).
    pub mine: Vec<MyRequest>,
    /// Song ids nobody should ask for now, with a code for why; see [`RequestDesk::taken`](crate::RequestDesk::taken).
    pub taken: HashMap<String, String>,
    /// What the background music plays.
    pub background_track: Option<String>,
    pub background_enabled: bool,
}

/// Why a guest's request was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuestRefusal {
    /// Not in the library, or not offered now.
    UnknownSong,
    /// The DJ takes no requests.
    Closed,
    Refused(Refusal),
}

impl From<Refusal> for GuestRefusal {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

/// A code the page words in the phone's language ("requested_by|Anna").
impl fmt::Display for GuestRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownSong => f.write_str("gone"),
            Self::Closed => f.write_str("closed"),
            Self::Refused(refusal) => refusal.fmt(f),
        }
    }
}

/// A row of the DJ phone's queue or requests.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DjSong {
    /// The song's id in the queue, the request's id among the requests.
    pub id: String,
    pub title: String,
    pub artist: String,
    /// Who asked for it.
    pub guest: Option<String>,
    pub available: bool,
    pub blacklisted: bool,
    pub is_next: bool,
    /// For requests.
    pub song_id: Option<String>,
}

/// A singer who could take part, and whether they do in the next song.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DjPlayer {
    pub id: i32,
    pub name: String,
    pub selected: bool,
    /// 0–1.
    pub mix_gain: f64,
    pub muted: bool,
    /// In a duet: 0 (also for both voices) or 1. −2: none.
    pub voice: Option<i32>,
    /// What counts for them: their own, or the app-wide one.
    pub difficulty: Difficulty,
}

/// Where the running song is, for the DJ phone's elapsed and remaining and its forward-only slider (game time). The phone
/// moves the time on between its polls.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DjTime {
    pub position_sec: f64,
    pub start_sec: f64,
    pub end_sec: f64,
    pub playing: bool,
    /// A long intro or break lies ahead.
    pub can_skip_to_lyrics: bool,
}

/// What the DJ's phone asks for every two seconds. The songbook adds the library's version and whether requests are taken.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DjState {
    #[serde(serialize_with = "in_lower_case")]
    pub playback: PlaybackState,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub is_duet: bool,
    /// In JSON its step, 0–5.
    #[serde(serialize_with = "as_step")]
    pub lyrics_hiding: LyricsHiding,
    /// Goes with any step of `lyrics_hiding`.
    pub is_speed_round: bool,
    /// `None` unless a song plays or is paused: then it can be skipped ahead.
    pub time: Option<DjTime>,
    /// The song has vocals and instrumental apart.
    pub has_track_mix: bool,
    pub vocals_gain: f64,
    pub instrumental_gain: f64,
    pub can_load: bool,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_resume: bool,
    pub can_stop: bool,
    pub can_home: bool,
    pub can_preview: bool,
    pub can_cancel_load: bool,
    /// Singers and their voices can be changed: nothing loads and nobody sings.
    pub can_manage_song_setup: bool,
    pub speed: f64,
    pub game_gain: f64,
    pub queue: Vec<DjSong>,
    pub requests: Vec<DjSong>,
    pub players: Vec<DjPlayer>,
    pub background_track: Option<String>,
    pub background_enabled: bool,
}

fn as_step<S: serde::Serializer>(hiding: &LyricsHiding, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_u8(hiding.step())
}

fn in_lower_case<S: serde::Serializer>(state: &PlaybackState, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&format!("{state:?}").to_lowercase())
}

/// Why a tap on the DJ's phone did nothing, in the app's language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DjRefused(pub String);
