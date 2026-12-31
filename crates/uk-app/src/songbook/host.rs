use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use uk_core::playback::PlaybackState;
use uk_core::players::{EveningSingers, NextSinger};
use uk_core::songbook::QueueView;
use uk_core::songs::Song;
use uk_media::youtube::YouTubeResolver;
use uk_songbook::{
    BackgroundAction, GameCommand, GameSwitches, MicCommand, MicRefused, MicsNow, PhoneControls, PhoneMicrophones, PhoneRefused,
    PhoneStart, QueueAdd, QueueRefused, RequestDesk, SingerChange, SingerRefused,
};
use uk_store::Library;

use crate::history::History;
use crate::ratings::Ratings;

/// The songs and where they are from.
pub trait SongLibrary: Send + Sync + 'static {
    /// The same `Arc` until the songs change.
    fn songs(&self) -> Arc<Vec<Song>>;

    /// The source is switched on, and connected or online.
    fn is_available(&self, source_id: &str) -> bool;

    fn source_label(&self, source_id: &str) -> String;

    /// `None` for USDB.
    fn source_folder(&self, source_id: &str) -> Option<PathBuf>;
}

impl SongLibrary for Library {
    fn songs(&self) -> Arc<Vec<Song>> {
        self.songs()
    }

    fn is_available(&self, source_id: &str) -> bool {
        self.is_available(source_id)
    }

    fn source_label(&self, source_id: &str) -> String {
        self.source_label(source_id)
    }

    fn source_folder(&self, source_id: &str) -> Option<PathBuf> {
        self.sources().into_iter().find(|source| source.id == source_id)?.path.map(PathBuf::from)
    }
}

/// What the songbook needs from the rest of the app. Called from the server's tasks, several at once.
pub trait PartyHost: Send + Sync + 'static {
    fn library(&self) -> &impl SongLibrary;

    fn marks(&self) -> Marks;

    /// The ids of the songs marked as favourites.
    fn favourites(&self) -> HashSet<String> {
        HashSet::new()
    }

    /// The queue, the requests and the stage at one moment.
    fn look<T>(&self, look: impl FnOnce(&PartyView) -> T) -> T;

    /// Changes the requests. Afterwards the app does what it does after every change of the party: observe, save, and
    /// tell its windows.
    fn change_requests<T>(&self, change: impl FnOnce(&mut RequestDesk, QueueView) -> T) -> T;

    /// The current phone controls. The backend adds the queue.
    fn controls(&self) -> PhoneControls;
    /// Stage lookups take precedence over a phone listening to a song.
    fn stage_loading(&self) -> bool;

    /// Called after checking the song, queue and playback state. LoadNext has become LoadQueued.
    fn run(&self, command: GameCommand) -> impl Future<Output = Result<(), PhoneRefused>> + Send;

    /// The room's background music.
    fn background(&self) -> Background {
        Background::default()
    }

    fn change_background(&self, _action: BackgroundAction) {}

    /// What phones think of the songs, and the one they may rate now.
    fn ratings(&self) -> &Ratings;

    /// A phone has rated a song: the library shows other stars.
    fn rated(&self) {}

    /// The singing sessions, for the host's phone.
    fn history(&self) -> &History;

    /// The result of the last song is on the TV.
    fn result_open(&self) -> bool {
        false
    }

    /// Names, holders of microphones, a line-up, a queue or requests: there is an evening to end, also with nothing sung.
    fn left_over(&self) -> bool {
        false
    }

    /// Empties all that, ends the open session and shows its summary on the TV. The session's id; `None`: nothing was sung.
    fn end_evening(&self) -> Result<Option<i64>, String> {
        Ok(None)
    }

    /// The text of a USDB song, which names its video. `None`: not right now.
    fn usdb_text(&self, _usdb_id: i32, _mtime: Option<i64>) -> impl Future<Output = Option<String>> + Send {
        async { None }
    }

    fn tv_controls_visible(&self) -> Option<bool> {
        None
    }

    fn make(
        &self,
        _request: uk_songbook::making::Make,
    ) -> impl Future<Output = Result<uk_songbook::making::Made, uk_songbook::making::Refused>> + Send {
        async { Err(uk_songbook::making::Refused::Later) }
    }

    fn mic_check(
        &self,
        _request: uk_songbook::room::MicCheck,
    ) -> impl Future<Output = Result<uk_songbook::room::CheckReply, uk_songbook::room::Refused>> + Send {
        async { Err(uk_songbook::room::Refused::Later) }
    }

    fn room(
        &self,
        _request: uk_songbook::room::Request,
    ) -> impl Future<Output = Result<Vec<uk_songbook::room::Section>, uk_songbook::room::Refused>> + Send {
        async { Err(uk_songbook::room::Refused::Later) }
    }

    fn difficulty(&self) -> uk_core::game::Difficulty {
        Default::default()
    }

    /// Tonight's singers (D22), in the order they came. The app keeps one list for its run; the TV shows it too.
    fn evening(&self) -> EveningSingers {
        EveningSingers::default()
    }

    /// By [`SingerChange::apply`], with the microphones as they are set up. The name as kept.
    fn change_singers(&self, change: SingerChange) -> Result<String, SingerRefused> {
        drop(change);
        Err(SingerRefused::Later)
    }

    /// A song from a phone, with its singers ([`QueueAdd::checked`]), next or at the end. `song` is offered to guests.
    fn add_to_queue(&self, song: Song, add: QueueAdd) -> Result<String, QueueRefused> {
        drop((song, add));
        Err(QueueRefused::Later)
    }

    /// As [`SongbookBackend::remove_from_queue`](uk_songbook::SongbookBackend::remove_from_queue).
    fn remove_from_queue(&self, id: String) -> impl Future<Output = bool> + Send {
        async move {
            drop(id);
            false
        }
    }

    /// The song that counts down.
    fn start(&self) -> Option<PhoneStart> {
        None
    }

    /// When the last song of this evening ended, sung through or not. `None`: the history knows.
    fn song_ended_at(&self) -> Option<DateTime<Utc>> {
        None
    }

    /// Other singers for the queue's entry `id`, as [`SongbookBackend::name_queued`](uk_songbook::SongbookBackend::name_queued).
    fn name_queued(&self, id: &str, singers: Vec<NextSinger>) -> Result<(), QueueRefused> {
        drop((id, singers));
        Err(QueueRefused::Later)
    }

    /// The microphones as set up, who holds which, the next song's check while the TV listens, and the song's.
    fn microphones(&self) -> MicsNow {
        MicsNow::default()
    }

    /// What hears the phones that are microphones; `None`: no sound.
    fn phone_mics(&self) -> Option<Arc<dyn PhoneMicrophones>> {
        None
    }

    /// By [`MicCommand::apply`].
    fn mic_command(&self, command: MicCommand) -> Result<(), MicRefused> {
        drop(command);
        Err(MicRefused::Later)
    }

    /// The singers of each queued song by its entry id; songs nobody named are left out.
    fn queue_singers(&self) -> HashMap<String, Vec<NextSinger>> {
        HashMap::new()
    }

    /// Hidden notes and points as the game shows them, and the volume of the whole output.
    fn game_switches(&self) -> GameSwitches {
        GameSwitches::default()
    }

    /// The one the songs on stage are looked up with, so that a video is looked up once for all. `None`: YouTube songs do
    /// not play.
    fn youtube(&self) -> Option<YouTubeResolver> {
        None
    }
}

/// Song ids with something against them. Guests do not get any of these songs.
#[derive(Debug, Clone, Default)]
pub struct Marks {
    pub broken: HashSet<String>,
    pub blacklisted: HashSet<String>,
    /// Could not be loaded.
    pub failed: HashSet<String>,
}

pub struct PartyView<'a> {
    pub desk: &'a RequestDesk,
    pub queue: Vec<QueueRow<'a>>,
    /// The entry being sung, for a queue that keeps it.
    pub active_index: Option<usize>,
    /// The loaded song, wherever it came from.
    pub on_stage: Option<&'a Song>,
    pub playback: PlaybackState,
}

pub struct QueueRow<'a> {
    /// Names the entry in the host's commands: the same song may be queued twice.
    pub entry_id: String,
    pub song: &'a Song,
}

impl PartyView<'_> {
    /// As the request desk wants it.
    pub(super) fn viewed<T>(&self, with: impl FnOnce(QueueView) -> T) -> T {
        let queue: Vec<&str> = self.queue.iter().map(|row| row.song.id.as_str()).collect();
        let loaded_song_id = self.on_stage.map(|song| song.id.as_str());
        with(QueueView { queue: &queue, active_index: self.active_index, loaded_song_id })
    }

    /// The place of the entry that comes next.
    pub(super) fn next_index(&self) -> usize {
        self.active_index.map_or(0, |active| active + 1)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Background {
    /// What it plays.
    pub track: Option<String>,
    pub enabled: bool,
}
