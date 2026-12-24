use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use chrono::Utc;
use serde_json::{Value, json};
use tempfile::TempDir;
use uk_app::history::History;
use uk_app::ratings::Ratings;
use uk_app::songbook::{Background, Marks, PartyHost, PartyView, QueueRow, SongLibrary, SongbookNews, SongbookService};
use uk_core::playback::PlaybackState;
use uk_core::songbook::QueueView;
use uk_core::songs::{Song, SongRepository, SongSource, UsdbCatalog, UsdbCatalogEntry};
use uk_http::reqwest::{self, StatusCode};
use uk_media::youtube::{YouTubeResolver, YtDlpAnswer};
use uk_songbook::{BackgroundAction, GameCommand, PhoneControls, PhoneLane, PhoneRefused, RequestDesk};
use uk_store::documents::{Document, SongbookDocument, SourcesDocument};
use uk_store::{
    Database, JsonSettingsStore, Library, LibraryTiming, SidecarLocator, SqliteSingingHistoryStore, SqliteSongRatingStore,
    SqliteSongRepository, SqliteUsdbCatalog,
};

pub const DISK: &str = "disk";
pub const USDB: &str = "usdb::7";
pub const CLIENT: &str = "0123456789abcdef";

/// The rest of the app: a library of three songs from a folder and one from USDB, a queue and a stage without sound.
pub struct Host {
    library: Library,
    pub party: Mutex<Party>,
    pub ratings: Ratings,
    pub history: History,
    pub youtube: YouTubeResolver,
    /// yt-dlp's error for the next lookups.
    pub youtube_error: Arc<Mutex<Option<&'static str>>>,
}

pub struct Party {
    /// Entries are numbered: a song may be there twice.
    pub queue: Vec<(u32, Song)>,
    pub desk: RequestDesk,
    pub on_stage: Option<Song>,
    pub playback: PlaybackState,
    pub controls: PhoneControls,
    pub loading: bool,
    pub result_open: bool,
    pub song_ended_at: Option<chrono::DateTime<Utc>>,
    pub left_over: bool,
    pub marks: Marks,
    pub favourites: std::collections::HashSet<String>,
    pub background: Background,
    /// What the app was asked to do.
    pub ran: Vec<GameCommand>,
    /// Its answer to the next commands.
    pub refuses: Option<String>,
    pub saved: usize,
    pub rated: usize,
    last_id: u32,
}

impl Party {
    fn new() -> Self {
        let player = |id, selected| PhoneLane { id, name: String::new(), selected, singer: None, mix_gain: 1.0, voice: None };
        let controls = PhoneControls {
            can_load: true,
            speed: 1.0,
            players: vec![player(1, true), player(2, false)],
            ..PhoneControls::default()
        };
        Self {
            queue: Vec::new(),
            desk: RequestDesk::default(),
            on_stage: None,
            playback: PlaybackState::Idle,
            controls,
            loading: false,
            result_open: false,
            song_ended_at: None,
            left_over: false,
            marks: Marks::default(),
            favourites: Default::default(),
            background: Background::default(),
            ran: Vec::new(),
            refuses: None,
            saved: 0,
            rated: 0,
            last_id: 0,
        }
    }

    pub fn enqueue(&mut self, song: Song) {
        self.last_id += 1;
        self.queue.push((self.last_id, song));
    }

    fn changed<T>(&mut self, change: impl FnOnce(&mut RequestDesk, QueueView) -> T) -> T {
        let queue: Vec<&str> = self.queue.iter().map(|(_, song)| song.id.as_str()).collect();
        let loaded_song_id = self.on_stage.as_ref().map(|song| song.id.as_str());
        let view = QueueView { queue: &queue, active_index: None, loaded_song_id };
        let answer = change(&mut self.desk, view);
        self.desk.observe(view);
        self.saved += 1;
        answer
    }

    fn load(&mut self, song: Song) {
        self.on_stage = Some(song);
        self.playback = PlaybackState::Loaded;
    }
}

impl Host {
    pub fn song(&self, id: &str) -> Song {
        self.library.songs().iter().find(|song| song.id == id).unwrap().clone()
    }

    pub fn party<T>(&self, with: impl FnOnce(&mut Party) -> T) -> T {
        with(&mut self.party.lock().unwrap())
    }

    pub fn enqueue(&self, ids: &[&str]) {
        ids.iter().for_each(|id| self.party(|party| party.enqueue(self.song(id))));
    }

    pub fn ran(&self) -> Vec<GameCommand> {
        self.party(|party| std::mem::take(&mut party.ran))
    }

    pub fn queue(&self) -> Vec<String> {
        self.party(|party| party.queue.iter().map(|(_, song)| song.id.clone()).collect())
    }

    pub fn go_online(&self, online: bool) {
        self.library.set_usdb_online(online);
    }
}

impl PartyHost for Host {
    fn library(&self) -> &impl SongLibrary {
        &self.library
    }

    fn marks(&self) -> Marks {
        self.party(|party| party.marks.clone())
    }

    fn favourites(&self) -> std::collections::HashSet<String> {
        self.party(|party| party.favourites.clone())
    }

    fn look<T>(&self, look: impl FnOnce(&PartyView) -> T) -> T {
        self.party(|party| {
            look(&PartyView {
                desk: &party.desk,
                queue: party.queue.iter().map(|(id, song)| QueueRow { entry_id: id.to_string(), song }).collect(),
                active_index: None,
                on_stage: party.on_stage.as_ref(),
                playback: party.playback,
            })
        })
    }

    fn change_requests<T>(&self, change: impl FnOnce(&mut RequestDesk, QueueView) -> T) -> T {
        self.party(|party| party.changed(change))
    }

    fn stage_loading(&self) -> bool {
        self.party(|p| p.loading)
    }

    fn controls(&self) -> PhoneControls {
        self.party(|party| PhoneControls { playback: party.playback, ..party.controls.clone() })
    }

    async fn run(&self, command: GameCommand) -> Result<(), PhoneRefused> {
        self.party(|party| {
            if let Some(reason) = party.refuses.clone() {
                return Err(PhoneRefused::said(reason));
            }

            party.ran.push(command.clone());
            match command {
                GameCommand::Load { song_id } => party.load(self.song(&song_id)),
                GameCommand::LoadQueued { song_id: id, .. } => {
                    let at = party.queue.iter().position(|(entry, _)| entry.to_string() == id).unwrap();
                    let (_, song) = party.queue.remove(at);
                    party.load(song);
                }
                GameCommand::RemoveFromQueue { song_id: id } => party.queue.retain(|(entry, _)| entry.to_string() != id),
                _ => {}
            }
            party.changed(|_, _| ());
            Ok(())
        })
    }

    fn background(&self) -> Background {
        self.party(|party| party.background.clone())
    }

    fn change_background(&self, action: BackgroundAction) {
        self.party(|party| party.background.enabled = action == BackgroundAction::Enable);
    }

    fn result_open(&self) -> bool {
        self.party(|party| party.result_open)
    }

    fn song_ended_at(&self) -> Option<chrono::DateTime<Utc>> {
        self.party(|party| party.song_ended_at)
    }

    fn left_over(&self) -> bool {
        self.party(|party| party.left_over)
    }

    fn end_evening(&self) -> Result<Option<i64>, String> {
        self.party(|party| party.left_over = false);
        self.ratings.evening_ended();
        self.history.end_evening(Utc::now())
    }

    async fn usdb_text(&self, usdb_id: i32, mtime: Option<i64>) -> Option<String> {
        Some(format!("#TITLE:t\n#ARTIST:a\n#VIDEO:v=vid{usdb_id:03}mt{:03}\n#BPM:100\nE\n", mtime?))
    }

    fn youtube(&self) -> Option<YouTubeResolver> {
        Some(self.youtube.clone())
    }

    fn ratings(&self) -> &Ratings {
        &self.ratings
    }

    fn rated(&self) {
        self.party(|party| party.rated += 1);
    }

    fn history(&self) -> &History {
        &self.history
    }
}

/// A YouTube that has one stream of sound for every video.
fn youtube(error: Arc<Mutex<Option<&'static str>>>) -> YouTubeResolver {
    let answer = move |arguments: &[String]| {
        if let Some(error) = *error.lock().unwrap() {
            return Ok(YtDlpAnswer { success: false, stdout: String::new(), stderr: format!("ERROR: {error}") });
        }
        let video = arguments.last().unwrap().split_once("v=").unwrap().1;
        let stream = json!({
            "format_id": "140", "url": format!("https://example.org/{video}"), "protocol": "https", "vcodec": "none",
            "acodec": "mp4a", "tbr": 128.0, "http_headers": { "User-Agent": "test" },
        });
        Ok(YtDlpAnswer { success: true, stdout: json!({ "formats": [stream] }).to_string(), stderr: String::new() })
    };
    YouTubeResolver::with(Arc::new(answer), SystemTime::now)
}

/// The app with its songbook on, and one guest's phone.
pub struct App {
    pub host: Arc<Host>,
    pub service: SongbookService<Host>,
    pub news: Arc<Mutex<Vec<SongbookNews>>>,
    pub folder: TempDir,
    http: reqwest::Client,
}

impl App {
    pub async fn started() -> Self {
        Self::started_with(|_| {}).await
    }

    /// `prepare`: the app's folder, before the app looks for its programs.
    pub async fn started_with(prepare: impl FnOnce(&Path)) -> Self {
        let app = Self::prepared(prepare, |_| {});
        app.service.songbook().start().await;
        assert_eq!(None, app.service.songbook().status().error);
        app
    }

    pub fn with(change: impl FnOnce(&mut SongbookDocument)) -> Self {
        Self::prepared(|_| {}, change)
    }

    fn prepared(prepare: impl FnOnce(&Path), change: impl FnOnce(&mut SongbookDocument)) -> Self {
        let folder = TempDir::new().unwrap();
        prepare(folder.path());
        let songs = folder.path().join("songs");
        std::fs::create_dir(&songs).unwrap();
        // An empty folder would be a drive that is not connected
        std::fs::write(songs.join("readme"), "").unwrap();
        let settings = JsonSettingsStore::new(folder.path());
        let sources = vec![SongSource::local_folder(DISK, songs.to_string_lossy())];
        SourcesDocument { sources, usdb_hidden: false }.save(&settings).unwrap();
        // Port 0: the system picks one that is free
        let mut document = SongbookDocument { port: 0, pin: "1234".to_owned(), ..SongbookDocument::default() };
        change(&mut document);
        document.save(&settings).unwrap();

        let database = Arc::new(Database::open(&folder.path().join("library.db")).unwrap());
        let library = library(&database, &songs, settings.clone());
        let youtube_error = Arc::default();
        let host = Arc::new(Host {
            library,
            party: Mutex::new(Party::new()),
            ratings: Ratings::open(SqliteSongRatingStore::new(database.clone())).unwrap(),
            history: History::open(SqliteSingingHistoryStore::new(database)).unwrap(),
            youtube: youtube(Arc::clone(&youtube_error)),
            youtube_error,
        });
        host.go_online(true);
        let news = Arc::new(Mutex::new(Vec::new()));
        let service = SongbookService::new(
            host.clone(),
            settings,
            SidecarLocator::in_folders([folder.path().to_owned()]),
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../languages"),
            folder.path(),
            {
                let news = news.clone();
                move |one| news.lock().unwrap().push(one)
            },
        );
        let http = uk_http::client().no_proxy().build().unwrap();
        Self { host, service, news, folder, http }
    }

    pub fn song_file(&self, name: &str) -> PathBuf {
        self.folder.path().join("songs").join(name)
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.service.songbook().status().port)
    }

    pub async fn get(&self, path: &str) -> (StatusCode, String) {
        let response = self.http.get(self.url(path)).send().await.unwrap();
        (response.status(), response.text().await.unwrap())
    }

    /// Without the body, which may be no text.
    pub async fn status_of(&self, path: &str) -> StatusCode {
        self.http.get(self.url(path)).send().await.unwrap().status()
    }

    pub async fn json(&self, path: &str) -> Value {
        let (status, body) = self.get(path).await;
        assert_eq!(StatusCode::OK, status, "{path}: {body}");
        serde_json::from_str(&body).unwrap()
    }

    /// What the guest's phone shows.
    pub async fn state(&self) -> Value {
        self.json(&format!("/api/state?client={CLIENT}")).await
    }

    /// The titles guests can choose from.
    pub async fn offered(&self) -> Vec<String> {
        let catalog = self.json("/api/library").await;
        catalog["songs"].as_array().unwrap().iter().map(|song| song[1].as_str().unwrap().to_owned()).collect()
    }

    pub async fn post(&self, path: &str, body: &Value) -> (StatusCode, Value) {
        let response = self.http.post(self.url(path)).json(body).send().await.unwrap();
        let status = response.status();
        (status, serde_json::from_str(&response.text().await.unwrap()).unwrap_or_default())
    }

    pub async fn ask_for(&self, song_id: &str, guest: &str) -> (StatusCode, Value) {
        self.post("/api/request", &json!({ "songId": song_id, "guest": guest, "client": CLIENT })).await
    }

    pub async fn cancel(&self, request_id: &str) -> StatusCode {
        self.post("/api/cancel", &json!({ "id": request_id, "client": CLIENT })).await.0
    }

    pub async fn background(&self, action: &str) -> StatusCode {
        self.post("/api/background", &json!({ "action": action })).await.0
    }

    pub fn accept(&self, id: &str) {
        self.host.party(|party| {
            let song_id = party.desk.accept(id).unwrap();
            party.enqueue(self.host.song(&song_id));
            party.changed(|_, _| ());
        });
    }
    pub async fn control(&self, action: Value) -> Result<(), String> {
        let (status, answer) = self.post("/api/control", &action).await;
        match status {
            StatusCode::OK => Ok(()),
            _ => Err(answer["message"].as_str().unwrap_or_default().to_owned()),
        }
    }

    pub fn messages(&self) -> Vec<SongbookNews> {
        let mut news = std::mem::take(&mut *self.news.lock().unwrap());
        news.retain(|one| *one != SongbookNews::Changed);
        news
    }
}

fn library(database: &Arc<Database>, songs: &Path, settings: JsonSettingsStore) -> Library {
    let text = |id: &str| {
        let file = songs.join(format!("{id}.txt"));
        std::fs::write(&file, "#TITLE:t\n#ARTIST:a\n#PREVIEWSTART:12.5\n#BPM:100\n: 0 4 60 la\nE\n").unwrap();
        file
    };
    let song = |id: &str, artist: &str, title: &str| Song {
        txt_path: Some(text(id).to_string_lossy().into_owned()),
        id: id.to_owned(),
        source_id: DISK.to_owned(),
        artist: artist.to_owned(),
        title: title.to_owned(),
        audio_path: Some(songs.join(format!("{id}.mp3")).to_string_lossy().into_owned()),
        cover_path: Some(songs.join(format!("{id}.jpg")).to_string_lossy().into_owned()),
        ..Song::default()
    };
    let repository = SqliteSongRepository::new(database.clone());
    let all = [song("abba", "ABBA", "Waterloo"), song("queen", "Queen", "Don't Stop Me Now"), song("toto", "Toto", "Africa")];
    repository.replace_source(DISK, &all).unwrap();
    let usdb = SqliteUsdbCatalog::new(database.clone());
    let entry = UsdbCatalogEntry {
        song_id: 7,
        artist: "Wham!".to_owned(),
        title: "Last Christmas".to_owned(),
        usdb_mtime: 5,
        ..UsdbCatalogEntry::default()
    };
    usdb.upsert(&[entry]).unwrap();
    Library::open(settings, repository, Arc::new(usdb), LibraryTiming::default(), Box::new(|_| {})).unwrap()
}

pub fn ids(ids: &[&str]) -> HashSet<String> {
    ids.iter().map(|&id| id.to_owned()).collect()
}
