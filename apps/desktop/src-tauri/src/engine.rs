//! The Python engine, started when the Creator needs it, watched while it runs, stopped with the app.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use uk_engine::{Config, Engine, Error, State};

use crate::desktop::{Desktop, lock, send};

const LOOK_EVERY: Duration = Duration::from_secs(2);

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
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct EngineChanged(pub EngineStatus);

pub struct EngineControl {
    /// Or why there is no engine here.
    config: Result<Config, String>,
    engine: Mutex<Option<Engine>>,
    status: Mutex<EngineStatus>,
}

impl EngineControl {
    /// `python` and `folder` as given on the command line; without them, the ones of this source folder. An installed app
    /// will look beside itself.
    pub fn new(data: &Path, python: Option<PathBuf>, folder: Option<PathBuf>) -> Self {
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let python = python
            .unwrap_or_else(|| repository.join(if cfg!(windows) { ".venv/Scripts/python.exe" } else { ".venv/bin/python" }));
        let folder = folder.unwrap_or_else(|| repository.join("creator/backend"));
        let config = match [&python, &folder.join("main.py")].into_iter().find(|path| !path.exists()) {
            Some(missing) => Err(format!("{} does not exist", missing.display())),
            None => Ok(Config::new(
                vec![python.display().to_string(), "main.py".into()],
                folder,
                data.join("creator"),
                env!("CARGO_PKG_VERSION"),
            )),
        };
        let status = match &config {
            Ok(_) => EngineStatus::default(),
            Err(error) => EngineStatus { state: EngineState::Failed, error: Some(error.clone()), ..EngineStatus::default() },
        };
        Self { config, engine: Mutex::default(), status: Mutex::new(status) }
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
                error: None,
            }
        });
        *lock(&self.engine) = Some(engine);
        let app = app.clone();
        thread::spawn(move || app.state::<Desktop>().engine.watch(&app, record.pid));
    }

    /// Until this engine ends or is stopped. Looks with a handle of its own, so that a busy engine holds nobody up.
    fn watch(&self, app: &AppHandle, pid: u32) {
        let Ok(config) = &self.config else { return };
        loop {
            thread::sleep(LOOK_EVERY);
            if !self.is_running(pid) {
                return;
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
