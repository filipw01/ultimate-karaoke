//! The Python engine, started when the Creator needs it, watched while it runs, stopped with the app.

use std::{
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use uk_engine::{Config, Engine, Error, State};

use crate::desktop::{Desktop, lock, send};

const LOOK_EVERY: Duration = Duration::from_secs(2);

/// An idle engine holds 4 to 10 GB after its first song and starts again in under a second: it is stopped when nobody has
/// needed it for this long. `--engine-idle-seconds <n>` for a check.
const IDLE: Duration = Duration::from_secs(180);
const ASK_QUEUE_EVERY: Duration = Duration::from_secs(10);

/// Measured: 0.25 s in the middle of a separation. The rest is for a slower computer.
const STOP_PATIENCE: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, Type)]
pub enum EngineState {
    #[default]
    Stopped,
    Starting,
    Ready,
    /// It runs and does not answer: it works on something.
    Busy,
    Stopping,
    /// It did not start, or ended by itself. `error` says why.
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub state: EngineState,
    pub pid: Option<u32>,
    pub port: Option<u16>,
    pub version: Option<String>,
    /// It was running already when the app looked.
    pub attached: bool,
    /// Started by hand: the app leaves it running.
    pub by_hand: bool,
    /// Its priority can be switched while a song plays; otherwise it is low all the time.
    pub can_switch_priority: bool,
    pub memory_mb: Option<u32>,
    /// Somebody sings: the queue waits and the engine runs at low priority.
    pub makes_room: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct EngineChanged(pub EngineStatus);

pub struct EngineControl {
    /// Or why there is no engine here.
    config: Result<Config, String>,
    engine: Mutex<Option<Engine>>,
    status: Mutex<EngineStatus>,
    room: Mutex<Room>,
    /// The page is in the Creator: its engine stays.
    in_use: AtomicBool,
    idle_after: Duration,
}

/// What the engine does while a song is sung.
#[derive(Default)]
struct Room {
    singing: bool,
    /// The queue was paused for the song, not by the user: it goes on afterwards.
    paused_queue: bool,
}

impl EngineControl {
    /// `python` and `folder` as given on the command line; without them, the ones of this source folder. An installed app
    /// will look beside itself.
    pub fn new(data: &Path, python: Option<PathBuf>, folder: Option<PathBuf>, idle_after: Option<Duration>) -> Self {
        #[cfg(target_os = "macos")]
        let (python, folder) = {
            let resources = std::env::current_exe().ok().and_then(|exe| {
                let contents = exe.parent()?.parent()?;
                (contents.file_name()? == "Contents").then(|| contents.join("Resources"))
            });
            match resources {
                Some(dir) => {
                    (python.or_else(|| Some(dir.join("python/bin/python3.12"))), folder.or_else(|| Some(dir.join("backend"))))
                }
                None => (python, folder),
            }
        };
        #[cfg(windows)]
        let (python, folder) = match std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_owned)) {
            Some(dir) if dir.join("VERSION").is_file() => {
                (python.or_else(|| Some(dir.join("python/python.exe"))), folder.or_else(|| Some(dir.join("backend"))))
            }
            _ => (python, folder),
        };
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let python = python
            .unwrap_or_else(|| repository.join(if cfg!(windows) { ".venv/Scripts/python.exe" } else { ".venv/bin/python" }));
        let folder = folder.unwrap_or_else(|| repository.join("creator/backend"));
        let config = match [&python, &folder.join("main.py")].into_iter().find(|path| !path.exists()) {
            Some(missing) => Err(format!("{} does not exist", missing.display())),
            None => Ok(Config::new(
                // It downloads nothing that nobody said yes to, and after YouTube's refusal waits for `making.rs`
                [&python.display().to_string(), "main.py", "--ask-before-downloads", "--hold-on-refusal"].map(Into::into).into(),
                folder,
                data.join("creator"),
                env!("CARGO_PKG_VERSION"),
            )),
        };
        let status = match &config {
            Ok(_) => EngineStatus::default(),
            Err(error) => EngineStatus { state: EngineState::Failed, error: Some(error.clone()), ..EngineStatus::default() },
        };
        Self {
            config,
            engine: Mutex::default(),
            status: Mutex::new(status),
            room: Mutex::default(),
            in_use: AtomicBool::default(),
            idle_after: idle_after.unwrap_or(IDLE),
        }
    }

    pub fn status(&self) -> EngineStatus {
        lock(&self.status).clone()
    }

    pub fn log_path(&self) -> Option<PathBuf> {
        self.config.as_ref().ok().map(|config| uk_engine::log_path(&config.data_dir))
    }

    fn tell(&self, app: &AppHandle, change: impl FnOnce(&mut EngineStatus)) {
        let status = {
            let mut status = lock(&self.status);
            let before = status.clone();
            change(&mut status);
            if *status == before {
                return;
            }
            status.clone()
        };
        send(app, EngineChanged(status));
    }

    fn fail(&self, app: &AppHandle, error: String) {
        log::warn!("Engine: {error}");
        self.tell(app, |s| *s = EngineStatus { state: EngineState::Failed, error: Some(error), ..EngineStatus::default() });
    }

    /// Uses an engine that runs already; starts none. After a crash of the app its engine goes on.
    pub fn attach(&self, app: &AppHandle) {
        if let Some(engine) = self.config.as_ref().ok().and_then(uk_engine::find)
            && lock(&self.status).state == EngineState::Stopped
        {
            self.take(app, engine);
        }
    }

    /// Returns when it answers or has failed; the state is told on the way.
    pub fn start(&self, app: &AppHandle) {
        let mut already = false;
        self.tell(app, |s| match s.state {
            EngineState::Stopped | EngineState::Failed => {
                *s = EngineStatus { state: EngineState::Starting, ..EngineStatus::default() }
            }
            _ => already = true,
        });
        if already {
            return;
        }
        let started = self.config.as_ref().map_err(Clone::clone).and_then(|config| ensure(config).map_err(|e| e.to_string()));
        match started {
            Ok(engine) => self.take(app, engine),
            Err(error) => self.fail(app, error),
        }
    }

    fn take(&self, app: &AppHandle, engine: Engine) {
        let record = engine.record.clone();
        log::info!(
            "Engine {} on port {}, process {}",
            if engine.attached { "found" } else { "started" },
            record.port,
            record.pid
        );
        self.tell(app, |s| {
            *s = EngineStatus {
                state: EngineState::Ready,
                pid: Some(record.pid),
                port: Some(record.port),
                version: Some(record.app_version.clone()),
                attached: engine.attached,
                by_hand: engine.is_by_hand(),
                can_switch_priority: record.scope.is_some(),
                memory_mb: memory(&engine),
                makes_room: false,
                error: None,
            }
        });
        *lock(&self.engine) = Some(engine);
        crate::creator::lend_usdb_login(app, record.port);
        {
            let mut room = lock(&self.room);
            // Another engine: it knows of no pause
            room.paused_queue = false;
            if room.singing {
                self.make_room(app, &mut room);
            }
        }
        let app = app.clone();
        thread::spawn(move || app.state::<Desktop>().engine.watch(&app, record.pid));
    }

    /// Until this engine ends or is stopped. Looks with a handle of its own, so that a busy engine holds nobody up.
    fn watch(&self, app: &AppHandle, pid: u32) {
        let Ok(config) = &self.config else { return };
        let (mut idle_since, mut asked) = (None, Instant::now());
        loop {
            thread::sleep(LOOK_EVERY);
            if !self.is_running(pid) {
                return;
            }
            if asked.elapsed() >= ASK_QUEUE_EVERY.min(self.idle_after) {
                asked = Instant::now();
                let since = self.is_idle().then(|| *idle_since.get_or_insert(asked));
                idle_since = since;
                if since.is_some_and(|since| since.elapsed() >= self.idle_after) {
                    log::info!("Nobody needs the engine");
                    return self.stop_idle(app);
                }
            }
            let found = uk_engine::find(config).filter(|engine| engine.record.pid == pid);
            let state = found.map(|mut engine| (engine.state(), memory(&engine)));
            // Somebody may have stopped it meanwhile.
            if !self.is_running(pid) {
                return;
            }
            match state {
                Some((State::Ready(_), memory_mb)) => {
                    self.tell(app, |s| (s.state, s.memory_mb) = (EngineState::Ready, memory_mb))
                }
                Some((State::Busy, memory_mb)) => self.tell(app, |s| (s.state, s.memory_mb) = (EngineState::Busy, memory_mb)),
                Some((State::Gone, _)) | None => {
                    // Its helpers may be left.
                    if let Some(mut engine) = lock(&self.engine).take() {
                        let _ = engine.stop(Duration::ZERO);
                    }
                    return self.fail(app, uk_engine::log_tail(&config.data_dir));
                }
            }
        }
    }

    /// A song begins or ends. While it is sung, the engine starts no further step and the game has the processor; a step
    /// that runs goes on at low priority. The one place for this: whoever plays songs calls it.
    pub fn set_singing(&self, app: &AppHandle, singing: bool) {
        let mut room = lock(&self.room);
        if room.singing == singing {
            return;
        }
        room.singing = singing;
        if singing && self.is_idle() {
            // All its memory, and nothing to pause. Whoever needs it next starts it again
            return self.stop_idle(app);
        }
        self.make_room(app, &mut room);
    }

    /// While the page is in the Creator, the engine is not stopped for being idle.
    pub fn set_in_use(&self, on: bool) {
        self.in_use.store(on, Ordering::Relaxed);
    }

    /// Nobody would miss it. An engine started by hand belongs to whoever started it; a paused queue would go on by itself
    /// after a restart.
    fn is_idle(&self) -> bool {
        let status = self.status();
        let Some(port) = status.port.filter(|_| status.state == EngineState::Ready && !status.by_hand) else { return false };
        !self.in_use.load(Ordering::Relaxed) && queue_of(port).is_ok_and(|queue| queue.is_empty())
    }

    fn stop_idle(&self, app: &AppHandle) {
        self.stop(app);
        // Somebody came to the Creator meanwhile: their start found it still running
        if self.in_use.load(Ordering::Relaxed) {
            let app = app.clone();
            thread::spawn(move || app.state::<Desktop>().engine.start(&app));
        }
    }

    fn make_room(&self, app: &AppHandle, room: &mut Room) {
        let Some(port) = lock(&self.status).port else { return };
        if let Some(engine) = lock(&self.engine).as_mut()
            && let Err(e) = engine.set_background(room.singing)
        {
            log::warn!("The engine's priority could not be changed: {e}");
        }
        if let Err(e) = pause_queue(port, room) {
            log::warn!("The engine's queue could not be {}: {e}", if room.singing { "paused" } else { "resumed" });
        }
        self.tell(app, |s| s.makes_room = room.singing);
    }

    fn is_running(&self, pid: u32) -> bool {
        let status = lock(&self.status);
        status.pid == Some(pid) && matches!(status.state, EngineState::Ready | EngineState::Busy)
    }

    pub fn stop(&self, app: &AppHandle) {
        let Some(mut engine) = lock(&self.engine).take() else { return };
        self.tell(app, |s| s.state = EngineState::Stopping);
        match engine.stop(STOP_PATIENCE) {
            Ok(gently) => {
                log::info!("Engine stopped{}", if gently { "" } else { " by force" });
                self.tell(app, |s| *s = EngineStatus::default());
            }
            Err(e) => self.fail(app, e.to_string()),
        }
    }

    /// The app ends: so does its engine, also one that is just starting. One started by hand goes on.
    pub fn stop_with_app(&self) {
        let Ok(config) = &self.config else { return };
        let starting = lock(&self.status).state == EngineState::Starting;
        let engine = lock(&self.engine).take().or_else(|| starting.then(|| uk_engine::find(config)).flatten());
        if let Some(mut engine) = engine.filter(|engine| !engine.is_by_hand())
            && let Err(e) = engine.stop(STOP_PATIENCE)
        {
            log::warn!("The engine could not be stopped: {e}");
        }
    }
}

/// For each question about the queue.
const PATIENCE: Option<Duration> = Some(Duration::from_secs(5));

#[derive(Deserialize)]
struct Queue {
    items: Vec<QueueItem>,
    paused: bool,
}

#[derive(Deserialize)]
struct QueueItem {
    state: String,
}

impl Queue {
    /// Nothing is worked on and nothing waits. Songs that are done or failed stay in it, also over a restart.
    fn is_empty(&self) -> bool {
        !self.paused && self.items.iter().all(|item| item.state == "ready" || item.state == "failed")
    }
}

fn queue_of(port: u16) -> Result<Queue, ureq::Error> {
    let url = format!("http://127.0.0.1:{port}/api/processing-queue");
    ureq::get(url).config().timeout_global(PATIENCE).build().call()?.body_mut().read_json()
}

fn post(port: u16, end: &str) -> Result<(), ureq::Error> {
    let url = format!("http://127.0.0.1:{port}/api/{end}");
    ureq::post(url).config().timeout_global(PATIENCE).build().send_empty().map(drop)
}

/// Pauses the queue for a song and has the models put away, or lets it go on if it was paused for one. A pause of the
/// user's stays. The engine lets go of the models when the step that runs is over.
fn pause_queue(port: u16, room: &mut Room) -> Result<(), ureq::Error> {
    if room.singing {
        if !queue_of(port)?.paused {
            post(port, "processing-queue/pause")?;
            room.paused_queue = true;
        }
        post(port, "memory/release")?;
    } else if std::mem::take(&mut room.paused_queue) {
        post(port, "processing-queue/resume")?;
    }
    Ok(())
}

/// An engine of another version is left over from before an update: it makes way.
fn ensure(config: &Config) -> Result<Engine, Error> {
    match uk_engine::ensure(config) {
        Err(Error::OtherVersion(_, version)) => {
            log::info!("An engine of version {version} is replaced");
            if let Some(mut old) = uk_engine::find(config) {
                old.stop(STOP_PATIENCE)?;
            }
            uk_engine::ensure(config)
        }
        other => other,
    }
}

fn memory(engine: &Engine) -> Option<u32> {
    engine.memory_mb().map(|(now, _)| now as u32)
}

#[cfg(test)]
pub mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::Arc,
    };

    use super::*;

    /// Takes one request per answer, in the engine's place.
    pub struct Listener {
        port: u16,
        requests: Arc<Mutex<Vec<String>>>,
        thread: Mutex<Option<thread::JoinHandle<()>>>,
    }

    impl Listener {
        pub fn start(answers: Vec<(u16, &'static str)>) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let requests = Arc::new(Mutex::new(Vec::new()));
            let seen = requests.clone();
            let thread = thread::spawn(move || {
                for (status, body) in answers {
                    let (mut stream, _) = listener.accept().unwrap();
                    lock(&seen).push(read_request(&mut stream));
                    let length = body.len();
                    let head = "Content-Type: application/json\r\nConnection: close";
                    write!(stream, "HTTP/1.1 {status} X\r\n{head}\r\nContent-Length: {length}\r\n\r\n{body}").unwrap();
                }
            });
            Self { port, requests, thread: Mutex::new(Some(thread)) }
        }

        pub fn url(&self, end: &str) -> String {
            format!("http://127.0.0.1:{}/api/{end}", self.port)
        }

        /// All of them, once every answer was given.
        pub fn requests(&self) -> Vec<String> {
            if let Some(thread) = lock(&self.thread).take() {
                thread.join().unwrap();
            }
            lock(&self.requests).clone()
        }
    }

    fn read_request(stream: &mut impl Read) -> String {
        let (mut bytes, mut part) = (Vec::new(), [0; 4096]);
        loop {
            let count = stream.read(&mut part).unwrap();
            bytes.extend_from_slice(&part[..count]);
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let Some(head) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
            let length = text.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ")?.trim().parse().ok());
            if count == 0 || bytes.len() - head - 4 >= length.unwrap_or(0) {
                return text;
            }
        }
    }

    fn lines(engine: &Listener) -> Vec<String> {
        engine.requests().iter().map(|r| r.lines().next().unwrap().replace(" HTTP/1.1", "")).collect()
    }

    #[test]
    fn the_queue_waits_while_somebody_sings() {
        let engine = Listener::start(vec![(200, r#"{"items": [], "paused": false}"#), (200, "{}"), (200, "{}"), (200, "{}")]);
        let mut room = Room { singing: true, ..Room::default() };
        pause_queue(engine.port, &mut room).unwrap();
        room.singing = false;
        pause_queue(engine.port, &mut room).unwrap();
        let expected =
            ["GET processing-queue", "POST processing-queue/pause", "POST memory/release", "POST processing-queue/resume"];
        assert_eq!(lines(&engine), expected.map(|line| line.replace(' ', " /api/")));
    }

    #[test]
    fn a_pause_of_the_users_outlives_the_song() {
        let engine = Listener::start(vec![(200, r#"{"items": [], "paused": true}"#), (200, "{}")]);
        let mut room = Room { singing: true, ..Room::default() };
        pause_queue(engine.port, &mut room).unwrap();
        room.singing = false;
        pause_queue(engine.port, &mut room).unwrap();
        assert_eq!(lines(&engine), ["GET /api/processing-queue", "POST /api/memory/release"]);
    }

    #[test]
    fn an_engine_with_work_or_a_pause_is_not_idle() {
        let is_empty = |json: &str| serde_json::from_str::<Queue>(json).unwrap().is_empty();
        assert!(is_empty(r#"{"items": [], "paused": false}"#));
        assert!(is_empty(r#"{"items": [{"state": "ready"}, {"state": "failed"}], "paused": false}"#));
        assert!(!is_empty(r#"{"items": [], "paused": true}"#));
        for state in ["waiting", "downloading", "separating", "lyrics", "generating"] {
            assert!(
                !is_empty(&format!(r#"{{"items": [{{"state": "ready"}}, {{"state": "{state}"}}], "paused": false}}"#)),
                "{state}"
            );
        }
    }
}
