//! The game over the app's one window, as in Ultrastar DJ's single-screen mode, and the song's video below its page.
//!
//! - [`awake`]: the screen does not go dark during a party.
//! - [`rules`]: when the game fills the window.
//! - [`pictures`]: the video below the page.
//! - Here: one thread that asks the rules, and the messages to the page.
//!
//! The rest of the app tells it what is new with [`stage_changed`] and [`song_changed`]; the stage's messages go through
//! [`send`].

mod awake;
mod pictures;
mod rules;

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use chrono::TimeDelta;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_specta::Event;
use uk_app::playback::LoadError;
use uk_core::localization::text;
use uk_core::playback::{PlaybackState, keep_screens_awake};
use uk_core::screens::GameMessage;
use uk_core::songs::Song;
use uk_store::DiskFiles;
use uk_video_layer::Rect;

use crate::commands::{Answer, away};
use crate::desktop::lock;
use crate::sound::sound;
use crate::stage::LoadAnswer;
use awake::Awake;
pub use pictures::VideoOf;
use rules::Rules;

/// Nothing else says that the party has paused for long enough to let the screen sleep.
const LOOK_EVERY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GameLayer {
    /// Higher is newer.
    pub revision: u32,
    /// The game fills the window.
    pub is_up: bool,
    /// The songbook's code fills the window.
    pub is_code_full_screen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct GameLayerChanged(pub GameLayer);

/// What the page's game view is told: `@uk/game-view`'s messages, and the pictures of the song on stage.
#[derive(Clone, Serialize)]
#[serde(untagged)]
enum ToPage<'a> {
    Game(&'a GameMessage),
    Pictures(&'a Pictures),
}

/// The page asks for them by the song, and sees no path.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(tag = "type", rename = "pictures", rename_all = "camelCase")]
struct Pictures {
    song_id: Option<String>,
    has_background: bool,
}

/// The messages have no types for the page's side here: they are `@uk/game-view`'s.
#[derive(Serialize, Type)]
#[serde(transparent)]
pub struct Untyped(#[specta(type = specta_typescript::Unknown)] serde_json::Value);

enum Ask {
    PageReady,
    Stage(PlaybackState, bool),
    PartyActed,
    BackToTv,
    End,
}

pub struct Game {
    asks: Mutex<Sender<Ask>>,
    layer: Mutex<GameLayer>,
    /// While it shows the game.
    page: Mutex<Option<Channel<Untyped>>>,
    pictures: Mutex<Pictures>,
}

impl Game {
    fn ask(&self, ask: Ask) {
        // Nobody listens any more while the app closes.
        let _ = lock(&self.asks).send(ask);
    }

    fn tell(&self, message: &ToPage) {
        let Some(page) = &*lock(&self.page) else { return };
        match serde_json::to_value(message) {
            // It fails when the window is just closing.
            Ok(message) => drop(page.send(Untyped(message))),
            Err(e) => log::error!("A message for the game view: {e}"),
        }
    }
}

// ── For the rest of the app ─────────────────────────────────────────────────

/// Once, with the window and the sound there.
pub fn start(app: &AppHandle, window: &WebviewWindow) {
    let (ask, asked) = channel();
    app.manage(Game { asks: Mutex::new(ask), layer: Mutex::default(), page: Mutex::default(), pictures: Mutex::default() });
    pictures::attach(app, window);
    let director = Director {
        app: app.clone(),
        rules: Rules::default(),
        has_code: false,
        awake: Awake::new(),
        party_acted_at: Instant::now(),
    };
    let body = move || director.run(&asked);
    std::thread::Builder::new().name("game layer".into()).spawn(body).expect("the system has a thread left");
}

/// The app ends: on the main thread, before the sound goes.
pub fn let_go(app: &AppHandle) {
    if let Some(game) = app.try_state::<Game>() {
        game.ask(Ask::End);
        pictures::take_away();
    }
}

/// The stage's message to the page. It returns at once.
pub fn send(app: &AppHandle, message: &GameMessage) {
    if let Some(game) = app.try_state::<Game>() {
        game.tell(&ToPage::Game(message));
    }
}

/// The song's video has a picture now.
pub fn shows_video(app: &AppHandle, source: VideoOf) -> bool {
    sound(app).is_ok_and(|sound| {
        let channel = match source {
            VideoOf::Game => &sound.media.game,
            VideoOf::Preview => &sound.media.editor,
        };
        channel.frames().latest().is_some()
    })
}

/// `StageChanged`.
pub fn stage_changed(app: &AppHandle) {
    if let (Some(game), Ok(sound)) = (app.try_state::<Game>(), sound(app)) {
        let stage = sound.show.stage.view();
        game.ask(Ask::Stage(stage.state, stage.code_full_screen));
    }
}

/// The queue is another one, or a phone did something. The screen stays awake for a while after that.
pub fn party_acted(app: &AppHandle) {
    if let Some(game) = app.try_state::<Game>() {
        game.ask(Ask::PartyActed);
    }
}

/// `PlaybackEvent::Changed`: another song may be on stage, with other pictures.
pub fn song_changed(app: &AppHandle) {
    let (Some(game), Ok(sound)) = (app.try_state::<Game>(), sound(app)) else { return };
    let song = sound.playback.song();
    let is_known = lock(&game.pictures).song_id == song.as_ref().map(|song| song.id.clone());
    if is_known {
        return;
    }
    let pictures = song.as_ref().map(Pictures::of).unwrap_or_default();
    *lock(&game.pictures) = pictures.clone();
    game.tell(&ToPage::Pictures(&pictures));
}

/// Answers `picture://localhost/stage/background`. The covers come by the song.
pub fn serve_background(app: &AppHandle) -> tauri::http::Response<Vec<u8>> {
    crate::details::serve_file(sound(app).ok().and_then(|sound| sound.playback.song()).and_then(|song| song.background_path))
}

impl Pictures {
    fn of(song: &Song) -> Self {
        use uk_core::songs::FileExistence;
        let has_background = song.background_path.as_ref().is_some_and(|path| DiskFiles.exists(path));
        Self { song_id: Some(song.id.clone()), has_background }
    }
}

// ── The thread ──────────────────────────────────────────────────────────────

struct Director {
    app: AppHandle,
    rules: Rules,
    /// The songbook's code fills the window.
    has_code: bool,
    awake: Awake,
    party_acted_at: Instant,
}

impl Director {
    fn run(mut self, asked: &Receiver<Ask>) {
        loop {
            let next = self.rules.return_at().map_or(LOOK_EVERY, |at| at.saturating_duration_since(Instant::now()));
            let interval = if self.rules.return_at().is_some() { Duration::from_secs(1) } else { LOOK_EVERY };
            match asked.recv_timeout(next.min(interval)) {
                Ok(Ask::End) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(ask) => self.answer(ask),
                Err(RecvTimeoutError::Timeout) => {}
            }
            let now = Instant::now();
            self.rules.pass(now);
            if let Some(deadline) = self.rules.return_at()
                && let Ok(sound) = sound(&self.app)
            {
                let desktop = self.app.state::<crate::desktop::Desktop>();
                let next = lock(&desktop.party).next_song();
                let seconds = deadline.saturating_duration_since(now).as_secs_f64().ceil() as u32;
                sound.show.stage.set_next(next, Some(seconds));
            }
            self.keep_awake();
            self.tell();
        }
    }

    fn answer(&mut self, ask: Ask) {
        match ask {
            Ask::PageReady => {
                if let Ok(sound) = sound(&self.app) {
                    sound.show.stage.show();
                }
            }
            Ask::Stage(state, has_code) => {
                self.has_code = has_code;
                if state != self.rules.state() {
                    self.party_acted_at = Instant::now();
                }
                if self.rules.state_changed(state, Instant::now()) {
                    self.present();
                }
            }
            Ask::PartyActed => self.party_acted_at = Instant::now(),
            Ask::BackToTv => self.rules.back_to_tv(),
            Ask::End => {}
        }
    }

    fn present(&self) {
        if let Ok(sound) = sound(&self.app) {
            // Hidden under the game it could be neither seen nor stopped.
            sound.playback.preview().pause();
        }
        if let Some(window) = self.app.get_webview_window("main")
            && !self.app.state::<crate::check::Check>().is_on()
        {
            let _ = window.unminimize().and_then(|()| window.set_focus());
        }
    }

    fn keep_awake(&mut self) {
        let since = TimeDelta::from_std(self.party_acted_at.elapsed()).unwrap_or(TimeDelta::MAX);
        let on = keep_screens_awake(self.rules.state(), self.rules.is_up(), since);
        self.awake.set(on, || text::get("screen.awake_reason", "Karaoke in progress"));
    }

    /// Says to the page what is new.
    fn tell(&self) {
        let game = self.app.state::<Game>();
        let mut layer = lock(&game.layer);
        let now = GameLayer { is_up: self.rules.is_up(), is_code_full_screen: self.has_code, ..*layer };
        if now != *layer {
            *layer = GameLayer { revision: layer.revision + 1, ..now };
            crate::desktop::send(&self.app, GameLayerChanged(*layer));
        }
    }
}

// ── Commands ────────────────────────────────────────────────────────────────

#[tauri::command]
pub fn game_layer(game: State<Game>) -> GameLayer {
    *lock(&game.layer)
}

/// Enough of the scores.
#[tauri::command]
pub fn back_to_tv(game: State<Game>) {
    game.ask(Ask::BackToTv);
}

/// The songbook's code over everything, for guests across the room. Not kept; it goes off by itself when a song begins and with the
/// songbook.
#[tauri::command]
pub async fn show_songbook_code(app: AppHandle, on: bool) -> Answer<()> {
    sound(&app)?.show.stage.set_code_full_screen(on);
    Ok(())
}

/// The page shows the game now, also after a reload: from now on it gets everything.
#[tauri::command]
pub fn watch_game(game: State<Game>, messages: Channel<Untyped>) {
    *lock(&game.page) = Some(messages);
    let pictures = lock(&game.pictures).clone();
    game.tell(&ToPage::Pictures(&pictures));
    game.ask(Ask::PageReady);
}

#[tauri::command]
pub fn stop_watching_game(game: State<Game>) {
    *lock(&game.page) = None;
}

/// A place in the window, in its logical pixels.
#[derive(Debug, Clone, Copy, Deserialize, Type)]
pub struct Hole {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Where the page is transparent for a song's video. null: nowhere now. False: nothing would be seen there but what is behind
/// the window, so the page stays closed.
#[tauri::command]
pub async fn set_video_hole(app: AppHandle, source: VideoOf, hole: Option<Hole>) -> Answer<bool> {
    let hole = hole.map(|Hole { x, y, width, height }| Rect { x, y, width, height });
    let (done, wait) = channel();
    let set = move || {
        let _ = done.send(pictures::set_hole(source, hole));
    };
    app.run_on_main_thread(set).map_err(|e| e.to_string())?;
    wait.recv_timeout(Duration::from_secs(5)).map_err(|e| e.to_string())
}

/// A YouTube video that is no song yet, into the host's headphones and the preview's hole. Waits until it plays. Why it does
/// not is only in the answer: the editor shows it.
#[tauri::command]
pub async fn preview_video(app: AppHandle, video_id: String) -> Answer<LoadAnswer> {
    away(app, move |app, _| {
        let sound = sound(app)?;
        let stage_is_loading = sound.playback.view().is_loading;
        Ok(match sound.playback.preview().load_video(&video_id, &sound.youtube, stage_is_loading) {
            Ok(()) => LoadAnswer::Loaded,
            Err(LoadError::Cancelled) => LoadAnswer::Cancelled,
            Err(LoadError::Failed(problem)) => LoadAnswer::Failed(problem.reasons.join("\n")),
        })
    })
    .await?
}

/// What became of the pictures, for a check.
#[derive(Debug, Serialize, Type)]
pub struct VideoStats {
    pub source: VideoOf,
    pub received: u32,
    pub shown: u32,
    pub discarded: u32,
}

#[tauri::command]
pub async fn video_stats(app: AppHandle) -> Answer<Vec<VideoStats>> {
    let (done, wait) = channel();
    app.run_on_main_thread(move || drop(done.send(pictures::stats()))).map_err(|e| e.to_string())?;
    let stats = wait.recv_timeout(Duration::from_secs(5)).map_err(|e| e.to_string())?;
    let stats = stats.into_iter().map(|(source, stats)| VideoStats {
        source,
        received: stats.received as u32,
        shown: stats.shown as u32,
        discarded: stats.discarded as u32,
    });
    Ok(stats.collect())
}

/// How far the song on stage is from its sound, for a check. Positive: ahead.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SongDrift {
    pub clock_ms: f64,
    pub picture_ms: f64,
}

#[tauri::command]
pub async fn song_drift(app: AppHandle) -> Answer<SongDrift> {
    away(app, |app, _| {
        let game = &sound(app)?.media.game;
        Ok(SongDrift { clock_ms: game.clock_drift_sec() * 1000.0, picture_ms: game.visual_drift_sec() * 1000.0 })
    })
    .await?
}

/// How late the generated voice of a check came to the scorer, and what its microphone's stream lost
/// ([`Hearing`](uk_app::hearing::Hearing)). With a real singer the lateness says nothing.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SongHearing {
    pub tones: u32,
    pub not_heard: u32,
    pub median_ms: f64,
    pub highest_ms: f64,
    /// How often the stream fell behind, and by how much in all.
    pub slips: u32,
    pub slipped_ms: f64,
    /// The longest time between two analyses.
    pub longest_gap_ms: f64,
}

/// Of the song that runs, or of the last one until the next starts.
#[tauri::command]
pub async fn song_hearing(app: AppHandle) -> Answer<Option<SongHearing>> {
    away(app, |app, _| {
        let hearing = sound(app)?.show.stage.hearing();
        Ok(hearing.map(|it| SongHearing {
            tones: it.tones,
            not_heard: it.not_heard,
            median_ms: it.median_ms,
            highest_ms: it.highest_ms,
            slips: it.mic.slips,
            slipped_ms: it.mic.slipped_ms,
            longest_gap_ms: it.mic.longest_gap_ms,
        }))
    })
    .await?
}
