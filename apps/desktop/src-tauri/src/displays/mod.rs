//! The singers' displays: their windows, who is on which, and the game over the DJ's window when there is only one screen.
//!
//! - [`awake`]: the screens do not go dark during a party.
//! - [`rules`]: what happens when, without windows.
//! - [`windows`]: the windows, and the video below their pages.
//! - Here: one thread that asks the rules and moves the windows, and the messages to the pages.
//!
//! The rest of the app tells it what is new with [`stage_changed`], [`players_changed`] and [`song_changed`]; the stage's
//! messages go through [`send`].

mod awake;
mod rules;
mod windows;

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use chrono::TimeDelta;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_specta::Event;
use uk_app::playback::LoadError;
use uk_app::ports::Microphones;
use uk_core::displays::{DisplayId as CoreDisplayId, SingleScreenMode as CoreSingleScreenMode};
use uk_core::localization::text;
use uk_core::playback::{PlaybackState, keep_screens_awake};
use uk_core::screens::GameMessage;
use uk_core::songs::Song;
use uk_store::DiskFiles;
use uk_store::documents::{DisplaysDocument, Document};
use uk_video_layer::Rect;

use crate::commands::{Answer, away};
use crate::desktop::{Desktop, Notice, NoticeKind, lock};
use crate::sound::sound;
use crate::stage::LoadAnswer;
use awake::Awake;
use rules::{BOTH, Do, Rules};
use windows::DJ;
pub use windows::VideoOf;

/// How often it looks for screens that came or went. No system tells it to every program in the same way.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// A window that is dragged reports every step.
const LOOK_AT_MOST_EVERY: Duration = Duration::from_millis(100);
/// Single-screen mode: the scores stay in front this long (they count up for about 4 s), unless a click or a key goes back
/// earlier.
const SCORES_IN_FRONT: Duration = Duration::from_secs(14);

/// For the displays' pages, which read the texts again (`display.ts`).
const LANGUAGE_CHANGED: &str = "language-changed";

/// `uk-core`'s, for the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum DisplayId {
    Beamer1,
    Beamer2,
}

impl From<CoreDisplayId> for DisplayId {
    fn from(id: CoreDisplayId) -> Self {
        match id {
            CoreDisplayId::Beamer1 => Self::Beamer1,
            CoreDisplayId::Beamer2 => Self::Beamer2,
        }
    }
}

impl From<DisplayId> for CoreDisplayId {
    fn from(id: DisplayId) -> Self {
        BOTH[id as usize]
    }
}

/// `uk-core`'s, for the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum SingleScreenMode {
    Automatic,
    On,
    Off,
}

impl From<CoreSingleScreenMode> for SingleScreenMode {
    fn from(mode: CoreSingleScreenMode) -> Self {
        match mode {
            CoreSingleScreenMode::Automatic => Self::Automatic,
            CoreSingleScreenMode::On => Self::On,
            CoreSingleScreenMode::Off => Self::Off,
        }
    }
}

impl From<SingleScreenMode> for CoreSingleScreenMode {
    fn from(mode: SingleScreenMode) -> Self {
        match mode {
            SingleScreenMode::Automatic => Self::Automatic,
            SingleScreenMode::On => Self::On,
            SingleScreenMode::Off => Self::Off,
        }
    }
}

/// For the Game Displays panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DisplaysView {
    /// Higher is newer.
    pub revision: u32,
    pub screen_count: u32,
    pub single_screen_mode: SingleScreenMode,
    /// Changes only after a song, so it can differ from what the mode asks for.
    pub is_single_screen: bool,
    /// The game fills this window now.
    pub has_game_layer: bool,
    /// The songbook's code fills every open display, or the DJ's window when there is none.
    pub is_code_full_screen: bool,
    pub displays: Vec<DisplayView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DisplayView {
    pub id: DisplayId,
    pub is_open: bool,
    pub is_fullscreen: bool,
    /// "BenQ MX525 · 1920×1080". null while it is closed.
    pub screen: Option<String>,
    /// As assigned, also in single-screen mode.
    pub player_ids: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct DisplaysChanged(pub DisplaysView);

/// What a display's page is told: `@uk/game-view`'s messages, and the pictures of the song on stage.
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

/// Who is on which display.
pub type Placed = Vec<(CoreDisplayId, Vec<i32>)>;

struct Page {
    window: String,
    channel: Channel<Untyped>,
}

enum Ask {
    Open(CoreDisplayId),
    Close(CoreDisplayId),
    Fullscreen(CoreDisplayId, bool),
    Mode(CoreSingleScreenMode),
    Assign(i32, Option<CoreDisplayId>),
    PageReady(CoreDisplayId),
    PageGone(CoreDisplayId),
    Closed(CoreDisplayId),
    Stage(PlaybackState, bool),
    PartyActed,
    Players,
    BackToDj,
    Look,
    End,
}

pub struct Displays {
    asks: Mutex<Sender<Ask>>,
    view: Mutex<DisplaysView>,
    pages: Mutex<[Option<Page>; 2]>,
    pictures: Mutex<Pictures>,
    placed: Mutex<Placed>,
}

impl Displays {
    fn ask(&self, ask: Ask) {
        // Nobody listens any more while the app closes.
        let _ = lock(&self.asks).send(ask);
    }
}

// ── For the rest of the app ─────────────────────────────────────────────────

/// Once, with the DJ's window there.
pub fn start(app: &AppHandle, dj: &WebviewWindow) {
    let (ask, asked) = channel();
    let document = DisplaysDocument::load(&app.state::<Desktop>().store);
    let screens = windows::look(app).map(|look| look.screens).unwrap_or_default();
    let rules = Rules::new(document, screens);
    app.manage(Displays {
        asks: Mutex::new(ask),
        view: Mutex::new(view(&rules, false, 0)),
        pages: Mutex::default(),
        pictures: Mutex::default(),
        placed: Mutex::default(),
    });
    windows::attach(app, dj, &[VideoOf::Preview, VideoOf::Game]);
    let director = Director {
        app: app.clone(),
        rules,
        return_at: None,
        has_code: false,
        awake: Awake::new(),
        party_acted_at: Instant::now(),
        players: None,
        told: None,
    };
    let body = move || director.run(asked);
    std::thread::Builder::new().name("displays".into()).spawn(body).expect("the system has a thread left");
}

/// The DJ's window closes, and the displays with it: they would keep the app running.
pub fn close_all(app: &AppHandle) {
    let Some(displays) = app.try_state::<Displays>() else { return };
    displays.ask(Ask::End);
    for window in BOTH.into_iter().filter_map(|id| windows::window(app, id)) {
        let _ = window.close();
    }
}

/// The app ends: on the main thread, before the sound goes.
pub fn let_go(app: &AppHandle) {
    if let Some(displays) = app.try_state::<Displays>() {
        displays.ask(Ask::End);
        windows::take_pictures_away(None);
    }
}

/// The stage's message to a display's page. It returns at once.
pub fn send(app: &AppHandle, display: CoreDisplayId, message: &GameMessage) {
    if let Some(displays) = app.try_state::<Displays>() {
        displays.tell(display, &ToPage::Game(message));
    }
}

/// Who is on which display that shows something. With a single screen that is everyone on Display 1, also before it opens.
/// `on_news::displays` hears of changes.
pub fn placed(app: &AppHandle) -> Placed {
    app.try_state::<Displays>().map(|displays| lock(&displays.placed).clone()).unwrap_or_default()
}

pub fn is_single_screen(app: &AppHandle) -> bool {
    app.try_state::<Displays>().is_some_and(|displays| lock(&displays.view).is_single_screen)
}

/// The song's video has a picture now.
pub fn shows_video(app: &AppHandle, source: VideoOf) -> bool {
    sound(app).is_ok_and(|sound| {
        let channel = match source {
            VideoOf::Game => &sound.media.game,
            VideoOf::Preview => &sound.media.preview,
        };
        channel.frames().latest().is_some()
    })
}

/// `StageChanged`.
pub fn stage_changed(app: &AppHandle) {
    if let (Some(displays), Ok(sound)) = (app.try_state::<Displays>(), sound(app)) {
        let stage = sound.show.stage.view();
        displays.ask(Ask::Stage(stage.state, stage.code_full_screen));
    }
}

/// The queue is another one, or a phone did something. With a single screen it stays awake for a while after that.
pub fn party_acted(app: &AppHandle) {
    if let Some(displays) = app.try_state::<Displays>() {
        displays.ask(Ask::PartyActed);
    }
}

/// `PlayersChanged`.
pub fn players_changed(app: &AppHandle) {
    if let Some(displays) = app.try_state::<Displays>() {
        displays.ask(Ask::Players);
    }
}

/// The texts are in another language now.
pub fn language_changed(app: &AppHandle) {
    for id in BOTH {
        if let Some(window) = windows::window(app, id) {
            let _ = window.set_title(&windows::title(id));
        }
    }
    let _ = app.emit(LANGUAGE_CHANGED, ());
}

/// `PlaybackEvent::Changed`: another song may be on stage, with other pictures.
pub fn song_changed(app: &AppHandle) {
    let (Some(displays), Ok(sound)) = (app.try_state::<Displays>(), sound(app)) else { return };
    let song = sound.playback.song();
    let is_known = lock(&displays.pictures).song_id == song.as_ref().map(|song| song.id.clone());
    if is_known {
        return;
    }
    let pictures = song.as_ref().map(Pictures::of).unwrap_or_default();
    *lock(&displays.pictures) = pictures.clone();
    for id in BOTH {
        displays.tell(id, &ToPage::Pictures(&pictures));
    }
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

impl Displays {
    fn tell(&self, display: CoreDisplayId, message: &ToPage) {
        let pages = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(page) = &pages[display as usize] else { return };
        match serde_json::to_value(message) {
            // It fails when the window is just closing.
            Ok(message) => drop(page.channel.send(Untyped(message))),
            Err(e) => log::error!("A display's message: {e}"),
        }
    }
}

// ── The thread ──────────────────────────────────────────────────────────────

struct Director {
    app: AppHandle,
    rules: Rules,
    /// When the scores have been in front for long enough.
    return_at: Option<Instant>,
    /// The songbook's code fills the displays.
    has_code: bool,
    awake: Awake,
    party_acted_at: Instant,
    /// What the stage was told last.
    players: Option<(bool, Placed)>,
    told: Option<DisplaysView>,
}

impl Director {
    fn run(mut self, asked: Receiver<Ask>) {
        let mut looked_at = Instant::now();
        self.tell();
        loop {
            let now = Instant::now();
            let next = self.return_at.into_iter().fold(looked_at + LOOK_EVERY, Instant::min);
            let first = match asked.recv_timeout(next.saturating_duration_since(now)) {
                Ok(ask) => Some(ask),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            let mut wants_look = first.is_none();
            for ask in first.into_iter().chain(asked.try_iter()) {
                match ask {
                    Ask::End => return,
                    Ask::Look => wants_look = true,
                    ask => self.answer(ask),
                }
            }
            if self.return_at.is_some_and(|at| at <= Instant::now()) {
                self.return_at = None;
                self.rules.back_to_dj();
            }
            if wants_look {
                let wait = (looked_at + LOOK_AT_MOST_EVERY).saturating_duration_since(Instant::now());
                std::thread::sleep(wait);
                looked_at = Instant::now();
                if let Some(look) = windows::look(&self.app) {
                    let todo = self.rules.look(&look);
                    self.carry_out(todo);
                }
            }
            self.tell();
        }
    }

    fn answer(&mut self, ask: Ask) {
        let todo = match ask {
            Ask::Open(id) => self.rules.open(id),
            Ask::Close(id) => vec![Do::Close(id)],
            Ask::Fullscreen(id, on) => {
                let done = windows::set_fullscreen(&self.app, id, on, self.rules.was_maximized(id));
                self.warn(done);
                vec![]
            }
            Ask::Mode(mode) => self.rules.set_mode(mode),
            Ask::Assign(player, display) => {
                self.rules.assign(player, display);
                vec![]
            }
            Ask::PageReady(id) => {
                self.stage(|stage| stage.open_display(id));
                vec![]
            }
            Ask::PageGone(id) => {
                self.stage(|stage| stage.close_display(id));
                vec![]
            }
            Ask::Closed(id) => {
                self.forget(id);
                vec![]
            }
            Ask::Stage(state, has_code) => {
                self.has_code = has_code;
                if state != self.rules.state() {
                    self.party_acted_at = Instant::now();
                }
                self.rules.state_changed(state)
            }
            Ask::PartyActed => {
                self.party_acted_at = Instant::now();
                vec![]
            }
            Ask::Players => {
                if let Ok(sound) = sound(&self.app) {
                    let with_mic: Vec<i32> = sound.show.desk.players().iter().filter(|p| p.mic.is_some()).map(|p| p.id).collect();
                    self.rules.keep_only(&with_mic);
                }
                vec![]
            }
            Ask::BackToDj => {
                self.return_at = None;
                self.rules.back_to_dj();
                vec![]
            }
            Ask::Look | Ask::End => vec![],
        };
        self.carry_out(todo);
    }

    fn carry_out(&mut self, todo: Vec<Do>) {
        let app = self.app.clone();
        for order in todo {
            match order {
                Do::Open(id, place) => {
                    log::info!("Display {} opens", id.number());
                    if let Err(e) = windows::open(&app, id, place.as_ref()) {
                        self.rules.closed(id);
                        self.warn(Err(e));
                    }
                }
                Do::Close(id) => {
                    if let Some(window) = windows::window(&app, id) {
                        let closed = window.close();
                        self.warn(closed);
                    }
                }
                Do::Park(id) => self.warn(windows::park(&app, id)),
                Do::GoHome(id, place) => self.warn(windows::go_home(&app, id, &place)),
                Do::ScreenLost(id, name) => self.stage(|stage| stage.screen_lost(id, &name)),
                Do::Tell(notice) => crate::desktop::send(&app, notice),
                Do::Present => {
                    if let Ok(sound) = sound(&app) {
                        // Hidden under the game it could be neither seen nor stopped.
                        sound.playback.preview().pause();
                    }
                    if let Some(window) = app.get_webview_window(DJ)
                        && !app.state::<crate::check::Check>().is_on()
                    {
                        let _ = window.unminimize().and_then(|()| window.set_focus());
                    }
                }
                Do::ReturnLater => self.return_at = Some(Instant::now() + SCORES_IN_FRONT),
                Do::StayHere => self.return_at = None,
            }
        }
    }

    fn forget(&mut self, id: CoreDisplayId) {
        log::info!("Display {} closed", id.number());
        self.rules.closed(id);
        let label = windows::label(id);
        let displays = self.app.state::<Displays>();
        let mut pages = displays.pages.lock().unwrap_or_else(PoisonError::into_inner);
        if pages[id as usize].as_ref().is_some_and(|page| page.window == label) {
            pages[id as usize] = None;
        }
        drop(pages);
        let _ = self.app.run_on_main_thread(move || windows::take_pictures_away(Some(label)));
        self.stage(|stage| stage.close_display(id));
    }

    fn stage(&self, tell: impl FnOnce(&uk_app::stage::Stage)) {
        if let Ok(sound) = sound(&self.app) {
            tell(&sound.show.stage);
        }
    }

    fn warn(&self, done: tauri::Result<()>) {
        if let Err(e) = done {
            log::warn!("A display's window: {e}");
            let notice = Notice { kind: NoticeKind::Warning, title: e.to_string(), detail: String::new() };
            crate::desktop::send(&self.app, notice);
        }
    }

    fn keep_awake(&mut self) {
        let has_screen = self.rules.has_game_layer() || BOTH.into_iter().any(|id| self.rules.is_open(id));
        let since = TimeDelta::from_std(self.party_acted_at.elapsed()).unwrap_or(TimeDelta::MAX);
        let on = keep_screens_awake(self.rules.state(), has_screen, self.rules.is_single(), since);
        self.awake.set(on, || text::get("screen.awake_reason", "Karaoke in progress"));
    }

    /// Saves, and says to the stage and to the page, what is new.
    fn tell(&mut self) {
        self.keep_awake();
        let displays = self.app.state::<Displays>();
        let players = (self.rules.is_single(), self.rules.players());
        if self.players.as_ref() != Some(&players) {
            self.stage(|stage| {
                stage.set_assignments(players.1.clone());
                stage.set_single_screen(players.0);
            });
            self.players = Some(players);
        }
        let is_shown = |id| self.rules.is_open(id) || self.rules.is_single() && id == CoreDisplayId::Beamer1;
        let placed: Vec<_> = self.rules.players().into_iter().filter(|(id, _)| is_shown(*id)).collect();
        let is_new = *lock(&displays.placed) != placed;
        if is_new {
            *lock(&displays.placed) = placed;
            crate::on_news::displays(&self.app);
        }
        let store = &self.app.state::<Desktop>().store;
        if *self.rules.document() != DisplaysDocument::load(store)
            && let Err(e) = self.rules.document().save(store)
        {
            log::warn!("The displays could not be saved: {e}");
        }
        let revision = self.told.as_ref().map_or(0, |told| told.revision);
        if self.told.as_ref() != Some(&view(&self.rules, self.has_code, revision)) {
            let now = view(&self.rules, self.has_code, revision + 1);
            *lock(&displays.view) = now.clone();
            crate::desktop::send(&self.app, DisplaysChanged(now.clone()));
            self.told = Some(now);
        }
    }
}

fn view(rules: &Rules, is_code_full_screen: bool, revision: u32) -> DisplaysView {
    DisplaysView {
        revision,
        screen_count: rules.screen_count() as u32,
        single_screen_mode: rules.document().single_screen.into(),
        is_single_screen: rules.is_single(),
        has_game_layer: rules.has_game_layer(),
        is_code_full_screen,
        displays: BOTH
            .map(|id| DisplayView {
                id: id.into(),
                is_open: rules.is_open(id),
                is_fullscreen: rules.is_fullscreen(id),
                screen: rules.screen_text(id),
                player_ids: rules.assigned(id).to_vec(),
            })
            .to_vec(),
    }
}

// ── Commands ────────────────────────────────────────────────────────────────

#[tauri::command]
pub fn displays(displays: State<Displays>) -> DisplaysView {
    lock(&displays.view).clone()
}

#[tauri::command]
pub fn set_single_screen_mode(displays: State<Displays>, mode: SingleScreenMode) {
    displays.ask(Ask::Mode(mode.into()));
}

/// Where it was the last time if that screen is there, else next to the DJ's window.
#[tauri::command]
pub fn open_display(displays: State<Displays>, id: DisplayId) {
    displays.ask(Ask::Open(id.into()));
}

#[tauri::command]
pub fn close_display(displays: State<Displays>, id: DisplayId) {
    displays.ask(Ask::Close(id.into()));
}

/// On the screen it is on.
#[tauri::command]
pub fn set_display_fullscreen(displays: State<Displays>, id: DisplayId, fullscreen: bool) {
    displays.ask(Ask::Fullscreen(id.into(), fullscreen));
}

/// null: on no display.
#[tauri::command]
pub fn assign_player(displays: State<Displays>, player_id: i32, display: Option<DisplayId>) {
    displays.ask(Ask::Assign(player_id, display.map(Into::into)));
}

/// Single-screen mode: enough of the scores.
#[tauri::command]
pub fn back_to_dj(displays: State<Displays>) {
    displays.ask(Ask::BackToDj);
}

/// The songbook's code over everything, for guests across the room. Not kept; it goes off by itself when a song begins, with the
/// songbook, and with the last display.
#[tauri::command]
pub async fn show_songbook_code(app: AppHandle, on: bool) -> Answer<()> {
    sound(&app)?.show.stage.set_code_full_screen(on);
    Ok(())
}

/// A page that shows the game is ready, also after a reload: from now on it gets everything. In the DJ's window that is
/// Display 1.
#[tauri::command]
pub fn watch_game(window: WebviewWindow, displays: State<Displays>, messages: Channel<Untyped>) {
    let id = BOTH.into_iter().find(|id| windows::label(*id) == window.label()).unwrap_or(CoreDisplayId::Beamer1);
    let page = Page { window: window.label().into(), channel: messages };
    displays.pages.lock().unwrap_or_else(PoisonError::into_inner)[id as usize] = Some(page);
    let pictures = lock(&displays.pictures).clone();
    displays.tell(id, &ToPage::Pictures(&pictures));
    displays.ask(Ask::PageReady(id));
}

/// The DJ's window shows no game any more.
#[tauri::command]
pub fn stop_watching_game(window: WebviewWindow, displays: State<Displays>) {
    let mut pages = displays.pages.lock().unwrap_or_else(PoisonError::into_inner);
    let at = pages.iter().position(|page| page.as_ref().is_some_and(|page| page.window == window.label()));
    if let Some(at) = at {
        pages[at] = None;
        displays.ask(Ask::PageGone(BOTH[at]));
    }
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
pub async fn set_video_hole(window: WebviewWindow, source: VideoOf, hole: Option<Hole>) -> Answer<bool> {
    let hole = hole.map(|Hole { x, y, width, height }| Rect { x, y, width, height });
    let label = window.label().to_owned();
    let (done, wait) = channel();
    let set = move || {
        let _ = done.send(windows::set_hole(&label, source, hole));
    };
    window.run_on_main_thread(set).map_err(|e| e.to_string())?;
    wait.recv_timeout(Duration::from_secs(5)).map_err(|e| e.to_string())
}

/// A YouTube video that is no song yet, into the DJ's headphones and the preview's hole. Waits until it plays. Why it does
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

/// What became of the pictures of one window, for a check.
#[derive(Debug, Serialize, Type)]
pub struct VideoStats {
    pub window: String,
    pub source: VideoOf,
    pub received: u32,
    pub shown: u32,
    pub discarded: u32,
}

#[tauri::command]
pub async fn video_stats(app: AppHandle) -> Answer<Vec<VideoStats>> {
    let (done, wait) = channel();
    app.run_on_main_thread(move || drop(done.send(windows::picture_stats()))).map_err(|e| e.to_string())?;
    let stats = wait.recv_timeout(Duration::from_secs(5)).map_err(|e| e.to_string())?;
    let stats = stats.into_iter().map(|(window, source, stats)| VideoStats {
        window,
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
