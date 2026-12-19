use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::path::PathBuf;

use serde::Serialize;
use uk_core::game::{Difficulty, LyricsHiding};
use uk_core::localization::text;
use uk_core::playback::PlaybackState;
use uk_core::songbook::{Refusal, SongbookCatalog};
use uk_core::songs::Song;

use uk_core::players::{EveningSingers, NextSinger};

use crate::{
    DjCommand, GameCommand, GameSwitches, MicCommand, MicRefused, MicsNow, PhoneAudio, QueueAdd, QueueRefused, SingerChange,
    SingerRefused,
};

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

    /// Half a minute of a song for the phone's own speaker, made first if it is not kept yet, which may take seconds.
    /// Dropped when the phone gives up.
    fn preview(&self, song_id: &str) -> impl Future<Output = Preview> + Send;

    /// The whole song for the phone's own speaker. Asked again for every range of it.
    fn phone_audio(&self, song_id: &str) -> impl Future<Output = PhoneAudio> + Send;

    /// A phone rates the song just sung. The stars are in range; a part left out keeps the phone's earlier ones. `false`:
    /// that song is not open for rating (any more).
    fn rate(
        &self,
        song_id: &str,
        client_id: &str,
        liked: Option<i32>,
        accuracy: Option<i32>,
    ) -> impl Future<Output = bool> + Send;

    /// What all phones think of a song, for its dialog.
    fn rating(&self, song_id: &str) -> impl Future<Output = GuestRating> + Send;

    /// The room's background music, which guests may switch and skip too.
    fn change_background(&self, action: BackgroundAction) -> impl Future<Output = ()> + Send;

    /// `client_id`: the DJ's phone rates songs too.
    fn dj_state(&self, client_id: Option<&str>) -> impl Future<Output = DjState> + Send;

    /// Runs what the DJ tapped on the phone. Values are in range; whether the moment allows it is for the app to say.
    fn dj_command(&self, command: DjCommand) -> impl Future<Output = Result<(), DjRefused>> + Send;

    /// Every singing session, the latest first.
    fn sessions(&self) -> impl Future<Output = Vec<PhoneSession>> + Send;

    /// `None`: there is no such session.
    fn session_summary(&self, id: i64) -> impl Future<Output = Option<PhoneSessionSummary>> + Send;

    /// Start returns a job immediately. Resolve the client to a singer and queue on completion.
    fn make(
        &self,
        _request: crate::making::Make,
    ) -> impl Future<Output = Result<crate::making::Made, crate::making::Refused>> + Send {
        async { Err(crate::making::Refused::Later) }
    }

    /// Last observation from the TV renderer. None if it cannot report its controls.
    fn tv_controls_visible(&self) -> Option<bool> {
        None
    }

    /// Return the current pages after each change. Validate ids and values against live settings.
    fn room(
        &self,
        _request: crate::room::Request,
    ) -> impl Future<Output = Result<Vec<crate::room::Section>, crate::room::Refused>> + Send {
        async { Err(crate::room::Refused::Later) }
    }

    /// Default for singers without a choice and unnamed voices.
    fn difficulty(&self) -> Difficulty {
        Default::default()
    }

    /// Tonight’s singers in arrival order.
    fn evening(&self) -> impl Future<Output = EveningSingers> + Send {
        async { EveningSingers::default() }
    }

    /// Changes tonight's singers by the rules of [`EveningSingers`], with the microphones' names. The name as kept.
    fn change_singers(&self, change: SingerChange) -> impl Future<Output = Result<String, SingerRefused>> + Send {
        async move {
            drop(change);
            Err(SingerRefused::Later)
        }
    }

    /// Adds a song to the queue with its singers, as [`QueueAdd::checked`] has them; nobody has to accept it.
    fn add_to_queue(&self, add: QueueAdd) -> impl Future<Output = Result<(), QueueRefused>> + Send {
        async move {
            drop(add);
            Err(QueueRefused::Later)
        }
    }

    /// The microphones: as set up, who holds which, and the plan of the next song.
    fn microphones(&self) -> impl Future<Output = MicsNow> + Send {
        async { MicsNow::default() }
    }

    /// Take, Pass, naming a voice, the answers to "Is this yours?" ([`MicCommand::apply`]).
    fn mic_command(&self, command: MicCommand) -> impl Future<Output = Result<(), MicRefused>> + Send {
        async move {
            drop(command);
            Err(MicRefused::Later)
        }
    }

    /// The singers of each queued song by its id in the queue ([`DjSong::id`]); a song nobody named is missing: whoever
    /// holds a microphone sings it.
    fn queue_singers(&self) -> impl Future<Output = HashMap<String, Vec<NextSinger>>> + Send {
        async { HashMap::new() }
    }

    /// The evening's session: the open one. `None` before its first song.
    fn tonight(&self) -> impl Future<Output = Option<PhoneSessionSummary>> + Send {
        async {
            let open = self.sessions().await.into_iter().find(|session| session.ended_at.is_none())?;
            self.session_summary(open.id).await
        }
    }

    fn game_switches(&self) -> impl Future<Output = GameSwitches> + Send {
        async { GameSwitches::default() }
    }

    /// Until the app has its own: seeking as [`DjCommand::SkipTo`], skipping a song as [`DjCommand::Stop`], the rest
    /// refused with "later".
    fn game_command(&self, command: GameCommand) -> impl Future<Output = Result<(), DjRefused>> + Send {
        async move {
            match command {
                GameCommand::SeekTo(sec) => self.dj_command(DjCommand::SkipTo(sec)).await,
                GameCommand::SkipSong => self.dj_command(DjCommand::Stop).await,
                _ => Err(DjRefused::later()),
            }
        }
    }
}

/// A song's clip for a phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    /// An MP3 file.
    Ready(PathBuf),
    /// There is nothing to play.
    None,
    /// Not right now: YouTube is busy or pauses, or USDB is away.
    Later,
}

/// The song phones may rate, from a song sung through until the next one starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RatingCard {
    /// New with each performance: a phone remembers the one it closed.
    pub round: String,
    pub song_id: String,
    pub title: String,
    pub artist: String,
    /// This phone's stars for the song, 1–5.
    pub liked: Option<i32>,
    pub accuracy: Option<i32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct GuestRating {
    /// Phones that rated it.
    pub count: usize,
    /// On average, 1–5.
    pub liked: Option<f64>,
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
    pub rating: Option<RatingCard>,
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
    /// To hear it on the phone.
    pub song_id: Option<String>,
}

/// A singer who could take part, and whether they do in the next song.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DjPlayer {
    pub id: i32,
    pub name: String,
    pub selected: bool,
    /// How loud their voice is in the speakers. In JSON the place of the MIX knob, 0–1
    /// ([`mix_scale`](uk_core::players::mix_scale)).
    #[serde(rename = "mixKnob", serialize_with = "as_knob")]
    pub mix_gain: f64,
    pub muted: bool,
    /// In a duet: 0 (also for both voices) or 1. −2: none.
    pub voice: Option<i32>,
    /// What counts for them: their own, or the app-wide one.
    pub difficulty: Difficulty,
    /// The name the DJ gave them. `None`: the phone says "Player 1" in its own language.
    pub singer_name: Option<String>,
}

/// A singing session. Times in UTC, as RFC 3339.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneSession {
    pub id: i64,
    /// `None`: the day it started is shown.
    pub name: Option<String>,
    pub started_at: String,
    /// `None` while it is open.
    pub ended_at: Option<String>,
    /// Sung in it so far.
    pub songs: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneSingerScore {
    pub player_id: i32,
    /// `None`: "Player 1".
    pub name: Option<String>,
    /// 0–1, as on the score screen. `None`: there was nothing to score.
    pub share: Option<f64>,
    pub score: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneSessionSong {
    pub title: String,
    pub artist: String,
    pub started_at: String,
    pub finished: bool,
    /// Sung at least half way: it counts for averages and the best score.
    pub counted: bool,
    pub sung_sec: f64,
    pub speed: f64,
    pub singers: Vec<PhoneSingerScore>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneSessionSinger {
    pub player_id: i32,
    pub name: Option<String>,
    pub songs: usize,
    /// Shares. `None` without a song that counts.
    pub average: Option<f64>,
    pub best: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneSessionSummary {
    pub session: PhoneSession,
    /// In the order they were sung.
    pub songs: Vec<PhoneSessionSong>,
    pub best: Option<PhoneSingerScore>,
    pub best_title: Option<String>,
    pub best_artist: Option<String>,
    pub singers: Vec<PhoneSessionSinger>,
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
    /// The one that is open.
    pub session: Option<PhoneSession>,
    pub rating: Option<RatingCard>,
    pub background_track: Option<String>,
    pub background_enabled: bool,
}

fn as_knob<S: serde::Serializer>(gain: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_f64(uk_core::players::mix_scale::to_knob(*gain))
}

fn as_step<S: serde::Serializer>(hiding: &LyricsHiding, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_u8(hiding.step())
}

fn in_lower_case<S: serde::Serializer>(state: &PlaybackState, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&format!("{state:?}").to_lowercase())
}

/// Why a tap on a phone did nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DjRefused {
    /// What the sofa page words in the phone's language: a text key ("game_player.skip_not_now"), [`Self::LATER`], or
    /// free text that it shows as it is.
    pub code: String,
    /// In the app's language, for the DJ page.
    pub message: String,
}

impl DjRefused {
    /// The code for what the app does not do yet.
    pub const LATER: &str = "later";

    /// A text the language files have; `english` while they are not loaded.
    pub fn new(key: &str, english: &str) -> Self {
        Self { code: key.to_owned(), message: text::get(key, english) }
    }

    /// Free text, in no language file.
    pub fn said(text: impl Into<String>) -> Self {
        let text = text.into();
        Self { code: text.clone(), message: text }
    }

    pub fn later() -> Self {
        Self { code: Self::LATER.to_owned(), message: text::get("sofa.control_later", "The TV cannot do this yet.") }
    }
}
