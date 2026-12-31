//! Starts, finds, slows down and stops the Python engine (`creator/backend`).
//!
//! One engine per data folder: a lock and a record (`engine.json`) in that folder decide, not the port. An engine
//! that does not answer is busy, not dead: it is dead when its process is gone. All calls block; the app makes them
//! away from its window thread. Measured in `spikes/s6-engine/RESULT.md`.

mod log_file;
mod process;

use std::{
    fs, io,
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

pub use log_file::{log_path, log_tail};

/// The engine's own default: an engine that somebody started by hand may be there.
pub const FORBIDDEN_PORT: u16 = 8001;

/// Tried first for the engine.
pub const DEFAULT_PORT: u16 = 8011;

/// Version of an engine started by hand, without the app.
const BY_HAND: &str = "dev";

/// The slowest answer of a busy engine was 1.15 s.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Debug)]
pub struct Config {
    /// The program and its first arguments, for example `python main.py`. `--port` and `--data-dir` are added.
    pub command: Vec<String>,
    pub working_dir: PathBuf,
    pub data_dir: PathBuf,
    /// Tried first. Another free port is taken when somebody else listens there.
    pub port: u16,
    /// Reported by the engine in `/api/health`, to recognise one left over from another version of the app.
    pub app_version: String,
    pub start_timeout: Duration,
    /// Most memory the engine and its helpers may use, as systemd writes it ("6G"). Beyond it the kernel ends the
    /// engine, not whatever else is open. Only where there is a systemd scope.
    pub memory_max: Option<String>,
    /// Use a systemd scope where the system has one. Without one the engine runs at low priority all the time.
    pub use_scope: bool,
}

impl Config {
    pub fn new(command: Vec<String>, working_dir: PathBuf, data_dir: PathBuf, app_version: &str) -> Self {
        Self {
            command,
            working_dir,
            data_dir,
            port: DEFAULT_PORT,
            app_version: app_version.into(),
            start_timeout: Duration::from_secs(90),
            memory_max: None,
            use_scope: true,
        }
    }
}

/// The engine of a data folder, written next to its data while it runs.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Record {
    pub pid: u32,
    /// When the process started, in seconds since 1970: tells it from a later process with the same id.
    pub started_sec: u64,
    pub port: u16,
    pub app_version: String,
    /// The systemd scope it runs in, where there is one.
    pub scope: Option<String>,
    /// The process it was started as. Its helpers end with it. None: not started by the app.
    pub group: Option<u32>,
}

/// What `/api/health` says. `pid` and `data_dir` are missing in engines older than this app.
#[derive(Clone, Debug, Deserialize)]
pub struct Health {
    pub status: String,
    pub version: String,
    pub pid: Option<u32>,
    pub data_dir: Option<PathBuf>,
}

impl Health {
    /// False when it says that it works on another data folder.
    fn may_be_for(&self, data_dir: &Path) -> bool {
        self.data_dir.as_ref().is_none_or(|dir| same_folder(dir, data_dir))
    }
}

#[derive(Debug)]
pub enum State {
    Ready(Health),
    /// Its process runs, but it did not answer: it works on something. Not a reason to start another one.
    Busy,
    /// Its process has ended.
    Gone,
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// The engine ended while we waited for it. Carries the end of its log.
    Died {
        code: Option<i32>,
        log: String,
    },
    NotReady(Duration),
    /// An engine of another app version runs on this data folder. The caller decides: `stop` it, then try again.
    OtherVersion(Record, String),
    ForbiddenPort,
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl std::error::Error for Error {}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Died { code: Some(code), log } => write!(f, "the engine ended (code {code}):\n{log}"),
            Self::Died { code: None, log } => write!(f, "the engine ended:\n{log}"),
            Self::NotReady(t) => write!(f, "the engine did not answer within {} s", t.as_secs()),
            Self::OtherVersion(r, v) => write!(f, "an engine of version {v} runs on this data folder (process {})", r.pid),
            Self::ForbiddenPort => write!(f, "port {FORBIDDEN_PORT} is left to an engine started by hand"),
        }
    }
}

#[derive(Debug)]
pub struct Engine {
    pub record: Record,
    /// True when it was running already.
    pub attached: bool,
    /// Present when we started it: it must be waited for, or it stays as a zombie.
    child: Option<Child>,
    data_dir: PathBuf,
}

/// The engine of the data folder: the running one, or a new one. Returns once it answers.
pub fn ensure(config: &Config) -> Result<Engine, Error> {
    if config.port == FORBIDDEN_PORT {
        return Err(Error::ForbiddenPort);
    }
    fs::create_dir_all(&config.data_dir)?;
    // Held until the engine answers: a second app that starts in the same second waits here, then finds the record.
    // The system releases it when this process ends, however it ends.
    let lock = fs::OpenOptions::new().create(true).append(true).open(config.data_dir.join("engine.lock"))?;
    lock.lock()?;

    if let Some(engine) = find(config) {
        let ready = wait_ready(engine.record.port, &config.data_dir, config.start_timeout, || {
            if process::is_running(&engine.record) { Ok(()) } else { Err(None) }
        });
        match ready {
            Ok(h) if h.version == config.app_version || h.version == BY_HAND => return Ok(engine),
            Ok(h) => return Err(Error::OtherVersion(engine.record, h.version)),
            Err(Error::Died { .. }) => {} // it was just ending: start a new one
            Err(e) => return Err(e),
        }
    }
    start(config)
}

/// The running engine of the data folder, without starting one: the app's own, or one that was started by hand on the
/// configured port and says that it works on this folder.
pub fn find(config: &Config) -> Option<Engine> {
    let engine = |record| Engine { record, attached: true, child: None, data_dir: config.data_dir.clone() };
    if let Some(record) = read_record(&config.data_dir).filter(process::is_running) {
        return Some(engine(record));
    }
    if !is_listening(config.port) {
        return None;
    }
    let health = health(config.port, ANSWER_TIMEOUT)?;
    let (pid, dir) = (health.pid?, health.data_dir?);
    if !same_folder(&dir, &config.data_dir) {
        return None;
    }
    let started_sec = process::started_sec(pid)?;
    Some(engine(Record { pid, started_sec, port: config.port, app_version: health.version, scope: None, group: None }))
}

fn start(config: &Config) -> Result<Engine, Error> {
    let port = free_port(config.port)?;
    let (log, log_start) = log_file::open(&config.data_dir)?;

    // A new name every time: systemd keeps the old scope for a moment after its last process has ended.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let scope = (config.use_scope && process::has_user_systemd()).then(|| format!("ultimate-karaoke-engine-{port}-{now}.scope"));
    let mut words: Vec<String> = Vec::new();
    if let Some(name) = &scope {
        // Puts itself into a new control group, then becomes the engine: the process id stays the same.
        words.extend(["systemd-run", "--user", "--scope", "--quiet", "--collect"].map(String::from));
        if let Some(limit) = &config.memory_max {
            words.extend([format!("--property=MemoryMax={limit}"), "--property=MemorySwapMax=1G".into()]);
        }
        words.extend([format!("--unit={name}"), "--".into()]);
    }
    words.extend(config.command.iter().cloned());
    words.extend(["--port".into(), port.to_string(), "--data-dir".into(), config.data_dir.display().to_string()]);
    let (program, arguments) = words.split_first().ok_or_else(|| io::Error::other("no command for the engine"))?;

    let mut command = Command::new(program);
    command
        .args(arguments)
        .current_dir(&config.working_dir)
        .env("ULTRASTAR_APP_VERSION", &config.app_version)
        .env("PYTHONIOENCODING", "utf-8:replace")
        .env("PYTHONUNBUFFERED", "1") // else the log lags behind by a block
        .stdin(Stdio::null())
        // Straight into the file, not through a pipe: the log goes on, and no write fails, when the app is gone.
        .stdout(log.try_clone()?)
        .stderr(log);
    #[cfg(target_os = "macos")]
    if config.working_dir.ends_with("Contents/Resources/backend") {
        // Keep bytecode out of the signed bundle. Only TorchCodec needs FFmpeg 7.
        command.env("PYTHONDONTWRITEBYTECODE", "1")
            .env("PYTHONNOUSERSITE", "1")
            .env_remove("PYTHONHOME")
            .env_remove("PYTHONPATH")
            .env("DYLD_LIBRARY_PATH", config.working_dir.join("../codec"));
    }
    process::own_group(&mut command, scope.is_none());
    let mut child = command.spawn()?;

    let pid = child.id();
    let mut record = Record {
        pid,
        started_sec: process::started_sec(pid).unwrap_or(0),
        port,
        app_version: config.app_version.clone(),
        scope,
        group: Some(pid),
    };
    write_record(&config.data_dir, &record)?;

    let ready = wait_ready(port, &config.data_dir, config.start_timeout, || match child.try_wait() {
        Ok(Some(status)) => Err(status.code()),
        _ => Ok(()),
    });
    // A virtual environment on Windows starts the real Python as a second process.
    if let Ok(Health { pid: Some(real), .. }) = ready
        && real != pid
        && let Some(started_sec) = process::started_sec(real)
    {
        (record.pid, record.started_sec) = (real, started_sec);
        write_record(&config.data_dir, &record)?;
    }
    let mut engine = Engine { record, attached: false, child: Some(child), data_dir: config.data_dir.clone() };
    match ready {
        Ok(_) => Ok(engine),
        Err(error) => {
            engine.stop(Duration::from_secs(2))?;
            Err(match error {
                Error::Died { code, .. } => Error::Died { code, log: log_file::log_since(&config.data_dir, log_start) },
                other => other,
            })
        }
    }
}

impl Engine {
    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.record.port)
    }

    /// Started by hand, not by the app: the app uses it and leaves it running.
    pub fn is_by_hand(&self) -> bool {
        self.record.group.is_none()
    }

    /// Asks the engine, and looks at its process when it does not answer.
    pub fn state(&mut self) -> State {
        if self.has_ended() {
            return State::Gone;
        }
        match health(self.record.port, ANSWER_TIMEOUT) {
            Some(h) if h.may_be_for(&self.data_dir) => State::Ready(h),
            _ if self.has_ended() => State::Gone,
            _ => State::Busy,
        }
    }

    fn has_ended(&mut self) -> bool {
        match &mut self.child {
            Some(child) => matches!(child.try_wait(), Ok(Some(_))),
            None => !process::is_running(&self.record),
        }
    }

    /// Memory of the engine and its helpers: now and at most so far, in MB. Known where there is a scope.
    pub fn memory_mb(&self) -> Option<(u64, u64)> {
        self.record.scope.as_ref()?;
        let group = fs::read_to_string(format!("/proc/{}/cgroup", self.record.pid)).ok()?;
        let dir = format!("/sys/fs/cgroup{}", group.trim().strip_prefix("0::")?);
        let read = |name: &str| Some(fs::read_to_string(format!("{dir}/{name}")).ok()?.trim().parse::<u64>().ok()? >> 20);
        Some((read("memory.current")?, read("memory.peak")?))
    }

    /// Behind everything else on this computer (while a song plays), or back to normal. `Ok(false)`: not possible
    /// here, and not needed if we started it: without a scope it runs at low priority all the time.
    ///
    /// Back to normal takes up to 3 s where all cores are busy (measured on Linux 7.3).
    ///
    /// Not with `nice`: without special rights Linux lets a process become nicer but never back.
    pub fn set_background(&self, background: bool) -> io::Result<bool> {
        let Some(scope) = &self.record.scope else { return Ok(false) };
        let weight = if background { "CPUWeight=idle" } else { "CPUWeight=100" };
        Ok(Command::new("systemctl").args(["--user", "set-property", "--runtime", scope, weight]).status()?.success())
    }

    /// Asks the engine to end, waits, then ends it and its helpers by force. Returns true when asking was enough.
    pub fn stop(&mut self, patience: Duration) -> io::Result<bool> {
        let mut gently = self.has_ended();
        if !gently {
            process::ask_to_end(self.record.pid);
            let end = Instant::now() + patience;
            while Instant::now() < end && !gently {
                sleep(Duration::from_millis(50));
                gently = self.has_ended();
            }
        }
        // Helpers (demucs, ffmpeg, yt-dlp) may be left, or everything.
        process::end_by_force(self.record.group, (!gently).then_some(self.record.pid));
        if let Some(child) = &mut self.child {
            child.wait()?;
        } else {
            let end = Instant::now() + Duration::from_secs(5);
            while process::is_running(&self.record) {
                if Instant::now() > end {
                    return Err(io::Error::other(format!("process {} of the engine does not end", self.record.pid)));
                }
                sleep(Duration::from_millis(20));
            }
        }
        // Only our own record: another app may have started the next engine already.
        if read_record(&self.data_dir).as_ref() == Some(&self.record) {
            let _ = fs::remove_file(self.data_dir.join("engine.json"));
        }
        Ok(gently)
    }
}

fn read_record(data_dir: &Path) -> Option<Record> {
    serde_json::from_slice(&fs::read(data_dir.join("engine.json")).ok()?).ok()
}

fn write_record(data_dir: &Path, record: &Record) -> io::Result<()> {
    let (tmp, path) = (data_dir.join("engine.json.tmp"), data_dir.join("engine.json"));
    fs::write(&tmp, serde_json::to_vec_pretty(record)?)?;
    fs::rename(tmp, path)
}

fn same_folder(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn is_listening(port: u16) -> bool {
    TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), Duration::from_millis(300)).is_ok()
}

/// The wanted port, or the next one that nobody listens on.
///
/// It asks and does not listen there itself to find out: a program that another thread starts in that moment would inherit
/// the listening socket and keep it until it has loaded, and the engine could not have the port.
fn free_port(wanted: u16) -> io::Result<u16> {
    (wanted..=wanted.saturating_add(100))
        .find(|&port| port != FORBIDDEN_PORT && !is_listening(port) && may_listen(port))
        .ok_or_else(|| io::Error::other(format!("no free port from {wanted} on")))
}

#[cfg(unix)]
fn may_listen(_port: u16) -> bool {
    true
}

/// Windows keeps ranges of ports for itself, which nobody listens on. Nothing is inherited there.
#[cfg(windows)]
fn may_listen(port: u16) -> bool {
    std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

fn health(port: u16, timeout: Duration) -> Option<Health> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(timeout)).build().into();
    let health: Health = agent.get(format!("http://127.0.0.1:{port}/api/health")).call().ok()?.body_mut().read_json().ok()?;
    (health.status == "ok").then_some(health)
}

/// Asks until the engine of this folder answers. `alive` gives the exit code when it has ended.
fn wait_ready(
    port: u16,
    data_dir: &Path,
    limit: Duration,
    mut alive: impl FnMut() -> Result<(), Option<i32>>,
) -> Result<Health, Error> {
    let start = Instant::now();
    loop {
        if let Err(code) = alive() {
            return Err(Error::Died { code, log: String::new() });
        }
        if let Some(h) = health(port, ANSWER_TIMEOUT).filter(|h| h.may_be_for(data_dir)) {
            return Ok(h);
        }
        if start.elapsed() > limit {
            return Err(Error::NotReady(limit));
        }
        sleep(Duration::from_millis(100));
    }
}
