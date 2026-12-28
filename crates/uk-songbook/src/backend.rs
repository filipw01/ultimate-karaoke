use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use uk_core::game::{Difficulty, LyricsHiding};
use uk_core::localization::{Said, text};
use uk_core::playback::PlaybackState;
use uk_core::songbook::{Refusal, SongbookCatalog};
use uk_core::songs::Song;

use uk_core::players::{EveningSingers, NextSinger};

use crate::{
    AllNumbers, Cover, CoverWidth, GameCommand, GameSwitches, MicCommand, MicRefused, MicsNow, PhoneAudio, PhoneMicrophones,
    QueueAdd, QueueRefused, SingerChange, SingerRefused, SongWords,
};

/// What the server needs from the app. Called from the server's tasks, several at once.
pub trait SongbookBackend: Send + Sync + 'static {
    /// Changes whenever [`catalog`](Self::catalog) would; see [`LibraryVersion`](crate::LibraryVersion).
    fn library_version(&self) -> u64;

    /// What guests can ask for now, for the phones to search and filter themselves. Called on a thread that may block,
    /// once per version.
    fn catalog(&self) -> SongbookCatalog;

    /// Changes whenever [`numbers`](Self::numbers) would. Phones ask for the numbers again only then.
    fn numbers_version(&self) -> u64 {
        0
    }

    /// How often songs were sung and how they were rated: apart from the catalog, which stays as it is all evening.
    fn numbers(&self) -> AllNumbers {
        AllNumbers::default()
    }

    /// A song's words, to read before it is chosen.
    fn words(&self, _song_id: &str) -> impl Future<Output = SongWords> + Send {
        async { SongWords::None }
    }

    /// Where the song's chorus starts in what [`phone_audio`](Self::phone_audio) plays: where its preview would.
    fn chorus_sec(&self, _song_id: &str) -> impl Future<Output = Option<f64>> + Send {
        async { None }
    }

    /// A song's cover, small. Its tag is the one of the catalog's row while the picture is the same. Dropped when the phone
    /// gives up.
    fn cover(&self, _song_id: &str, _width: CoverWidth) -> impl Future<Output = Cover<PathBuf>> + Send {
        async { Cover::None }
    }

    /// The cover's main colour, dark enough for white text: "#7a2b3c".
    fn cover_color(&self, _song_id: &str) -> impl Future<Output = Cover<String>> + Send {
        async { Cover::None }
    }

    /// What hears the phones that are microphones; `None`: this computer has no sound.
    fn phone_mics(&self) -> Option<Arc<dyn PhoneMicrophones>> {
        None
    }

    /// Somebody's phone is in the browser's warning, or out of it (`None`): the TV can help. `warning`: the browser
    /// ("iphone", "android") and the address that phone opened the songbook by.
    fn phone_warning(&self, _client: &str, _warning: Option<(&str, &str)>) -> impl Future<Output = ()> + Send {
        async {}
    }

    /// `client_id`: the phone's random id, for its own requests.
    fn guest_state(&self, client_id: Option<&str>) -> impl Future<Output = GuestState> + Send;

    fn request(&self, song_id: &str, guest: &str, client_id: &str) -> impl Future<Output = Result<(), GuestRefusal>> + Send;

    /// Takes back the phone's own request while the host has not decided. `false`: too late, or not theirs.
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

    fn controls(&self) -> impl Future<Output = PhoneControls> + Send;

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

    /// Adds a song to the queue with its singers, as [`QueueAdd::checked`] has them; nobody has to accept it. The new
    /// entry's [`QueueSong::id`].
    fn add_to_queue(&self, add: QueueAdd) -> impl Future<Output = Result<String, QueueRefused>> + Send {
        async move {
            drop(add);
            Err(QueueRefused::Later)
        }
    }

    /// Takes an entry out of the queue by its [`QueueSong::id`], also one that waits on the stage. `false`: it is gone
    /// already, or being sung.
    fn remove_from_queue(&self, _id: &str) -> impl Future<Output = bool> + Send {
        async { false }
    }

    /// The song being counted down.
    fn start(&self) -> impl Future<Output = Option<PhoneStart>> + Send {
        async { None }
    }

    /// Other singers for a queued song, by its id in the queue ([`QueueSong::id`]); it keeps its place. Until its countdown:
    /// then, or when it is gone, [`QueueRefused::UnknownSong`]. As [`crate::checked`] has them.
    fn name_queued(&self, id: &str, singers: Vec<NextSinger>) -> impl Future<Output = Result<(), QueueRefused>> + Send {
        async move {
            drop((id, singers));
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

    /// The singers of each queued song by its id in the queue ([`QueueSong::id`]); a song nobody named is missing: whoever
    /// holds a microphone sings it.
    fn queue_singers(&self) -> impl Future<Output = HashMap<String, Vec<NextSinger>>> + Send {
        async { HashMap::new() }
    }

    /// The evening's session: the open one. `None` before its first song.
    fn tonight(&self) -> impl Future<Output = Option<PhoneSessionSummary>> + Send;

    /// Ends the evening by hand: names, microphones, queue and requests are emptied. The TV shows its summary, and so does
    /// the phone; `None`: nothing was sung.
    fn end_evening(&self) -> impl Future<Output = Result<Option<PhoneSessionSummary>, EveningNotEnded>> + Send {
        async { Ok(None) }
    }

    fn game_switches(&self) -> impl Future<Output = GameSwitches> + Send {
        async { GameSwitches::default() }
    }

    /// The phone supplied valid values. The app decides whether the command is allowed now.
    fn game_command(&self, command: GameCommand) -> impl Future<Output = Result<(), PhoneRefused>> + Send;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EveningNotEnded {
    /// A song runs, and its score belongs to this evening.
    InSong,
    Failed,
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
/// requests are taken, and the session.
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
    /// The TV shows the result of a song: any phone may close it.
    pub result_open: bool,
    /// Seconds since the last song of the open evening ended. `None`: one runs, or nothing was sung.
    pub idle_sec: Option<u64>,
    /// Somebody is there, something is queued or an evening is open: it can be ended.
    pub can_end: bool,
}

/// Why a guest's request was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuestRefusal {
    /// Not in the library, or not offered now.
    UnknownSong,
    /// The host takes no requests.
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

/// A queued song, identified by its entry even if the song occurs twice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSong {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub available: bool,
    pub blacklisted: bool,
    pub is_next: bool,
    /// To hear it on the phone.
    pub song_id: Option<String>,
}

/// A singer who could take part, and whether they do in the next song.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneLane {
    pub id: i32,
    /// The microphone's.
    pub name: String,
    /// They sing the song on stage. While it runs and after it, an unnamed voice does so only if it was heard.
    pub selected: bool,
    /// Who sings into it; `None`: nobody, or a voice without a name.
    pub singer: Option<String>,
    /// How loud their voice is in the speakers. In JSON the place of the MIX knob, 0–1
    /// ([`mix_scale`](uk_core::players::mix_scale)).
    #[serde(rename = "mixKnob", serialize_with = "as_knob")]
    pub mix_gain: f64,
    /// In a duet: 0 (also for both voices) or 1. −2: none.
    pub voice: Option<i32>,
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
    pub voice: i32,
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
    pub song_id: String,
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

/// Playback position and seek range in game time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneTime {
    pub position_sec: f64,
    pub start_sec: f64,
    pub end_sec: f64,
    pub playing: bool,
    /// A long intro or break lies ahead.
    pub can_skip_to_lyrics: bool,
}

/// A song that counts down: any phone can take it back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneStart {
    /// Another one for each start, so that a late tap does not take back the next.
    pub id: String,
    /// For so long it can.
    pub cancel_ms: u32,
}

/// The song on the stage: loaded, counted down, sung, or its scores are shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnStageSong {
    pub song_id: String,
    /// Its [`QueueSong::id`], also after it left the queue.
    pub entry_id: String,
}

/// Playback, lanes and queue shared by all phones.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneControls {
    pub voice_names: [Option<String>; 2],
    #[serde(serialize_with = "in_lower_case")]
    pub playback: PlaybackState,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub on_stage: Option<OnStageSong>,
    pub is_duet: bool,
    /// In JSON its step, 0–5.
    #[serde(serialize_with = "as_step")]
    pub lyrics_hiding: LyricsHiding,
    /// Goes with any step of `lyrics_hiding`.
    pub is_speed_round: bool,
    /// `None` unless a song plays or is paused: then it can be skipped ahead.
    pub time: Option<PhoneTime>,
    /// The song has vocals and instrumental apart.
    pub has_track_mix: bool,
    pub vocals_gain: f64,
    pub instrumental_gain: f64,
    pub can_load: bool,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_resume: bool,
    pub speed: f64,
    pub queue: Vec<QueueSong>,
    pub players: Vec<PhoneLane>,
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
#[derive(Debug, Clone, PartialEq)]
pub struct PhoneRefused {
    /// What the sofa page words in the phone's language: a text key ("transport.skip_not_now"), [`Self::LATER`], or
    /// free text that it shows as it is.
    pub code: String,
    /// Fallback in the app's language.
    pub message: String,
    /// Why a song did not load. If there are any, a phone gets them as `message`, in its own language, one line each.
    pub reasons: Vec<Said>,
}

impl PhoneRefused {
    /// The code for what the app does not do yet.
    pub const LATER: &str = "later";
    /// The code for a song that does not load: `message` says why.
    pub const NOT_LOADED: &str = "not_loaded";

    /// A text the language files have; `english` while they are not loaded.
    pub fn new(key: &str, english: &str) -> Self {
        Self { code: key.to_owned(), message: text::get(key, english), reasons: Vec::new() }
    }

    /// A code that the page has words for; `english` is only the fallback.
    pub fn coded(code: &str, english: &str) -> Self {
        Self { code: code.to_owned(), message: english.to_owned(), reasons: Vec::new() }
    }

    /// Free text, in no language file.
    pub fn said(text: impl Into<String>) -> Self {
        let text = text.into();
        Self { code: text.clone(), message: text, reasons: Vec::new() }
    }

    pub fn later() -> Self {
        Self { code: Self::LATER.to_owned(), ..Self::new("sofa.control_later", "The TV cannot do this yet.") }
    }

    pub fn not_loaded(reasons: Vec<Said>) -> Self {
        let message = reasons.iter().map(Said::as_str).collect::<Vec<_>>().join("\n");
        Self { code: Self::NOT_LOADED.to_owned(), message, reasons }
    }
}
