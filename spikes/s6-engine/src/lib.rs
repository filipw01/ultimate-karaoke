//! Starts, finds, slows down and stops the Python engine. What `crates/uk-engine` could become. See RESULT.md.
//!
//! One engine per data folder: a lock and a record (`engine.json`) in that folder decide, not the port.

use std::{
    fs::{self, File, OpenOptions},
    io,
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

/// The owner may be running the real Creator Tool on this port.
pub const FORBIDDEN_PORT: u16 = 8001;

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
    /// engine, not whatever else is open.
    pub memory_max: Option<String>,
}

/// The engine of a data folder, written next to its data while it runs.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Record {
    pub pid: i32,
    /// Start time of the process in clock ticks: the same number again means the same process, not a reused id.
    pub started_ticks: u64,
    pub port: u16,
    pub app_version: String,
    /// The systemd scope it runs in, where there is one.
    pub scope: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Health {
    pub status: String,
    pub version: String,
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// The engine ended while we waited for it. Carries the end of its log.
    Died { code: Option<i32>, log: String },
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

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Died { code, log } => write!(f, "the engine ended (code {code:?}):\n{log}"),
            Self::NotReady(t) => write!(f, "the engine did not answer within {} s", t.as_secs()),
            Self::OtherVersion(r, v) => write!(f, "an engine of version {v} runs on this data folder (process {})", r.pid),
            Self::ForbiddenPort => write!(f, "port {FORBIDDEN_PORT} belongs to the real Creator Tool"),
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

pub fn log_path(data_dir: &Path) -> PathBuf {
    data_dir.join("engine.log")
}

/// The engine of the data folder: the running one, or a new one. Returns once it answers.
pub fn ensure(config: &Config) -> Result<Engine, Error> {
    if config.port == FORBIDDEN_PORT {
        return Err(Error::ForbiddenPort);
    }
    fs::create_dir_all(&config.data_dir)?;
    // Held until the engine answers: a second app that starts in the same second waits here, then finds the record.
    // The kernel releases it when this process ends, however it ends.
    let lock = OpenOptions::new().create(true).append(true).open(config.data_dir.join("engine.lock"))?;
    lock.lock()?;

    if let Some(record) = read_record(&config.data_dir).filter(is_running) {
        let health = wait_ready(record.port, config.start_timeout, || is_running(&record).then_some(()).ok_or(None));
        match health {
            Ok(h) if h.version == config.app_version => {
                return Ok(Engine { record, attached: true, child: None, data_dir: config.data_dir.clone() });
            }
            Ok(h) => return Err(Error::OtherVersion(record, h.version)),
            Err(Error::Died { .. }) => {} // it was just ending: start a new one
            Err(e) => return Err(e),
        }
    }
    start(config)
}

fn start(config: &Config) -> Result<Engine, Error> {
    let port = free_port(config.port)?;
    let log = open_log(&config.data_dir)?;
    let log_start = log.metadata()?.len();

    // A new name every time: systemd keeps the old scope for a moment after its last process has ended.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let scope = has_user_systemd().then(|| format!("ultimate-karaoke-engine-{port}-{now}.scope"));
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

    let mut child = Command::new(&words[0])
        .args(&words[1..])
        .current_dir(&config.working_dir)
        .env("ULTRASTAR_APP_VERSION", &config.app_version)
        .env("PYTHONIOENCODING", "utf-8:replace")
        .env("PYTHONUNBUFFERED", "1") // else the log lags behind by a block
        .stdin(Stdio::null())
        // Straight into the file, not through a pipe: the log goes on, and no write fails, when the app is gone.
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0) // its helpers can be ended with it, and Ctrl+C in a terminal does not reach it
        .spawn()?;

    let record = Record {
        pid: child.id() as i32,
        started_ticks: started_ticks(child.id() as i32).unwrap_or(0),
        port,
        app_version: config.app_version.clone(),
        scope,
    };
    write_record(&config.data_dir, &record)?;

    let ready = wait_ready(port, config.start_timeout, || match child.try_wait() {
        Ok(Some(status)) => Err(status.code()),
        _ => Ok(()),
    });
    let mut engine = Engine { record, attached: false, child: Some(child), data_dir: config.data_dir.clone() };
    match ready {
        Ok(_) => Ok(engine),
        Err(error) => {
            engine.stop(Duration::from_secs(2))?;
            Err(match error {
                Error::Died { code, .. } => Error::Died { code, log: log_since(&config.data_dir, log_start) },
                other => other,
            })
        }
    }
}

impl Engine {
    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.record.port)
    }

    /// Memory of the engine and its helpers: now and at most so far, in MB.
    pub fn memory_mb(&self) -> Option<(u64, u64)> {
        let group = fs::read_to_string(format!("/proc/{}/cgroup", self.record.pid)).ok()?;
        let dir = format!("/sys/fs/cgroup{}", group.trim().strip_prefix("0::")?);
        let read = |name: &str| Some(fs::read_to_string(format!("{dir}/{name}")).ok()?.trim().parse::<u64>().ok()? >> 20);
        self.record.scope.as_ref()?;
        Some((read("memory.current")?, read("memory.peak")?))
    }

    pub fn health(&self) -> Option<Health> {
        health(self.record.port, Duration::from_secs(5))
    }

    /// Behind everything else on this computer, or back to normal. `Ok(false)`: not possible here.
    ///
    /// Not with `nice`: without special rights Linux lets a process become nicer but never back.
    pub fn set_background(&self, background: bool) -> io::Result<bool> {
        let Some(scope) = &self.record.scope else { return Ok(false) };
        let weight = if background { "CPUWeight=idle" } else { "CPUWeight=100" };
        Ok(Command::new("systemctl").args(["--user", "set-property", "--runtime", scope, weight]).status()?.success())
    }

    /// Asks the engine to end, waits, then ends it and its helpers by force. Returns true when asking was enough.
    pub fn stop(&mut self, patience: Duration) -> io::Result<bool> {
        let pid = self.record.pid;
        let ended = |child: &mut Option<Child>| match child {
            Some(c) => matches!(c.try_wait(), Ok(Some(_))),
            None => !is_running(&self.record),
        };
        let mut gently = ended(&mut self.child);
        if !gently {
            // SAFETY: plain system calls. The record was checked against the start time of the process.
            unsafe { libc::kill(pid, libc::SIGTERM) };
            let end = Instant::now() + patience;
            while Instant::now() < end && !gently {
                sleep(Duration::from_millis(50));
                gently = ended(&mut self.child);
            }
        }
        // Helpers (demucs, ffmpeg, yt-dlp) may be left, or everything.
        unsafe { libc::kill(-pid, libc::SIGKILL) };
        if let Some(child) = &mut self.child {
            child.wait()?;
        } else {
            while is_running(&self.record) {
                sleep(Duration::from_millis(20));
            }
        }
        let _ = fs::remove_file(self.data_dir.join("engine.json"));
        Ok(gently)
    }
}

/// The running engine of a data folder, without starting one.
pub fn running(data_dir: &Path) -> Option<Engine> {
    let record = read_record(data_dir).filter(is_running)?;
    Some(Engine { record, attached: true, child: None, data_dir: data_dir.into() })
}

fn read_record(data_dir: &Path) -> Option<Record> {
    serde_json::from_slice(&fs::read(data_dir.join("engine.json")).ok()?).ok()
}

fn write_record(data_dir: &Path, record: &Record) -> io::Result<()> {
    let (tmp, path) = (data_dir.join("engine.json.tmp"), data_dir.join("engine.json"));
    fs::write(&tmp, serde_json::to_vec_pretty(record)?)?;
    fs::rename(tmp, path)
}

/// Fields of `/proc/<pid>/stat` after the name: state first.
fn proc_stat(pid: i32) -> Option<Vec<String>> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    Some(stat.rsplit_once(')')?.1.split_whitespace().map(String::from).collect())
}

fn started_ticks(pid: i32) -> Option<u64> {
    proc_stat(pid)?.get(19)?.parse().ok()
}

fn is_running(record: &Record) -> bool {
    proc_stat(record.pid).is_some_and(|f| f[0] != "Z" && f.get(19).and_then(|t| t.parse().ok()) == Some(record.started_ticks))
}

fn free_port(wanted: u16) -> io::Result<u16> {
    let taken = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, wanted)), Duration::from_millis(300)).is_ok();
    if !taken && TcpListener::bind((Ipv4Addr::LOCALHOST, wanted)).is_ok() {
        return Ok(wanted);
    }
    Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?.local_addr()?.port())
}

/// Appends to the log; a large one is kept once as `engine.log.1`.
fn open_log(data_dir: &Path) -> io::Result<File> {
    use io::Write;
    let path = log_path(data_dir);
    if fs::metadata(&path).is_ok_and(|m| m.len() > 5_000_000) {
        fs::rename(&path, path.with_extension("log.1"))?;
    }
    let mut log = OpenOptions::new().create(true).append(true).open(path)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    writeln!(log, "\n--- engine start (t={now}) ---")?;
    Ok(log)
}

fn log_since(data_dir: &Path, start: u64) -> String {
    let bytes = fs::read(log_path(data_dir)).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes[(start as usize).min(bytes.len())..]).into_owned();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(20)..].join("\n")
}

fn has_user_systemd() -> bool {
    Command::new("systemctl")
        .args(["--user", "show", "--property=Version"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn health(port: u16, timeout: Duration) -> Option<Health> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(timeout)).build().into();
    let health: Health = agent.get(format!("http://127.0.0.1:{port}/api/health")).call().ok()?.body_mut().read_json().ok()?;
    (health.status == "ok").then_some(health)
}

/// Asks until the engine answers. `alive` gives the exit code when it has ended.
fn wait_ready(port: u16, limit: Duration, mut alive: impl FnMut() -> Result<(), Option<i32>>) -> Result<Health, Error> {
    let start = Instant::now();
    loop {
        if let Err(code) = alive() {
            return Err(Error::Died { code, log: String::new() });
        }
        if let Some(h) = health(port, Duration::from_secs(2)) {
            return Ok(h);
        }
        if start.elapsed() > limit {
            return Err(Error::NotReady(limit));
        }
        sleep(Duration::from_millis(100));
    }
}
