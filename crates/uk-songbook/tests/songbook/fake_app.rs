use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::{DateTime, Utc};
use uk_core::game::{Difficulty, LyricsHiding};
use uk_core::playback::PlaybackState;
use uk_core::queue::Playlist;
use uk_core::songbook::{NewRequest, QueueView, SongbookCatalog};
use uk_core::songs::Song;
use uk_songbook::{
    BackgroundAction, DjCommand, DjPlayer, DjRefused, DjSong, DjState, DjTime, GuestRefusal, GuestSong, GuestState,
    LibraryVersion, PhoneAudioSource, RequestDesk, SongbookBackend,
};

/// An app with a library, a queue and requests, that plays nothing.
pub struct FakeApp {
    pub songs: Vec<Song>,
    pub version: LibraryVersion,
    pub party: Mutex<Party>,
    pub audio: Mutex<Option<PhoneAudioSource>>,
    pub catalogs_built: AtomicUsize,
}

#[derive(Default)]
pub struct Party {
    pub queue: Playlist,
    pub desk: RequestDesk,
    pub loaded: Option<String>,
    pub commands: Vec<DjCommand>,
    pub background: Vec<BackgroundAction>,
    /// The answer to the next commands.
    pub refuses: Option<String>,
}

impl Party {
    /// Runs `with` on the queue as the desk sees it.
    pub fn viewed<T>(&mut self, with: impl FnOnce(&mut RequestDesk, QueueView) -> T) -> T {
        let ids: Vec<&str> = self.queue.items().iter().map(|s| s.id.as_str()).collect();
        let view = QueueView { queue: &ids, active_index: self.queue.active_index(), loaded_song_id: self.loaded.as_deref() };
        with(&mut self.desk, view)
    }
}

pub fn song(id: &str, artist: &str, title: &str) -> Song {
    Song { id: id.to_owned(), artist: artist.to_owned(), title: title.to_owned(), ..Song::default() }
}

impl FakeApp {
    pub fn new() -> Self {
        let mut queen = song("queen", "Queen", "Don't Stop Me Now");
        queen.year = Some(1978);
        queen.language = Some("English".to_owned());
        queen.genre = Some("Rock, Pop".to_owned());
        let mut duet = song("duet", "Łona & Webber", "Nie pytaj nas <b>\"'&");
        duet.is_duet = true;
        duet.usdb_id = Some(7);
        Self {
            songs: vec![queen, duet, song("abba", "ABBA", "Waterloo"), song("toto", "Toto", "Africa")],
            version: LibraryVersion::new(),
            party: Mutex::default(),
            audio: Mutex::default(),
            catalogs_built: AtomicUsize::new(0),
        }
    }

    pub fn find(&self, id: &str) -> Option<Song> {
        self.songs.iter().find(|s| s.id == id).cloned()
    }

    pub fn commands(&self) -> Vec<DjCommand> {
        self.party.lock().unwrap().commands.clone()
    }
}

pub fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

impl SongbookBackend for FakeApp {
    fn library_version(&self) -> u64 {
        self.version.get()
    }

    fn catalog(&self) -> SongbookCatalog {
        self.catalogs_built.fetch_add(1, Ordering::Relaxed);
        SongbookCatalog::build(&self.songs, &Default::default())
    }

    async fn guest_state(&self, client_id: Option<&str>) -> GuestState {
        let mut party = self.party.lock().unwrap();
        let queue = party.queue.items().iter().map(|s| GuestSong::new(s, "My songs")).collect();
        let now_playing = party.loaded.as_deref().and_then(|id| self.find(id)).map(|s| GuestSong::new(&s, "My songs"));
        party.viewed(|desk, view| GuestState {
            now_playing,
            queue,
            song_count: self.songs.len(),
            mine: client_id.map(|id| desk.mine(id, view, |song| self.find(song))).unwrap_or_default(),
            taken: desk.taken(view),
            background_track: Some("Chill – Waves".to_owned()),
            background_enabled: true,
        })
    }

    async fn request(&self, song_id: &str, guest: &str, client_id: &str) -> Result<(), GuestRefusal> {
        self.find(song_id).ok_or(GuestRefusal::UnknownSong)?;
        let mut party = self.party.lock().unwrap();
        party.viewed(|desk, view| desk.request(NewRequest { song_id, guest, client_id }, now(), view))?;
        Ok(())
    }

    async fn cancel(&self, request_id: &str, client_id: &str) -> bool {
        self.party.lock().unwrap().desk.cancel(request_id, client_id)
    }

    async fn phone_audio(&self, song_id: &str) -> Option<PhoneAudioSource> {
        self.find(song_id)?;
        self.audio.lock().unwrap().clone()
    }

    async fn change_background(&self, action: BackgroundAction) {
        self.party.lock().unwrap().background.push(action);
    }

    async fn dj_state(&self) -> DjState {
        let party = self.party.lock().unwrap();
        let row = |id: &str, song: &Song| DjSong {
            id: id.to_owned(),
            title: song.title.clone(),
            artist: song.artist.clone(),
            available: true,
            ..DjSong::default()
        };
        let requests = party.desk.waiting().into_iter().map(|r| DjSong {
            guest: Some(r.guest),
            song_id: Some(r.song_id.clone()),
            ..row(&r.id, &self.find(&r.song_id).unwrap())
        });
        DjState {
            playback: PlaybackState::Countdown,
            lyrics_hiding: LyricsHiding::EveryOtherWord,
            time: Some(DjTime { position_sec: 12.5, start_sec: 0.0, end_sec: 200.0, playing: true, can_skip_to_lyrics: true }),
            speed: 1.0,
            game_gain: 0.8,
            queue: party.queue.items().iter().map(|s| row(&s.id, s)).collect(),
            requests: requests.collect(),
            players: vec![DjPlayer {
                id: 1,
                name: "Anna".to_owned(),
                selected: true,
                mix_gain: 0.5,
                muted: false,
                voice: Some(-2),
                difficulty: Difficulty::Easy,
            }],
            ..DjState::default()
        }
    }

    async fn dj_command(&self, command: DjCommand) -> Result<(), DjRefused> {
        let mut party = self.party.lock().unwrap();
        if let Some(reason) = party.refuses.clone() {
            return Err(DjRefused(reason));
        }

        party.commands.push(command);
        Ok(())
    }
}
