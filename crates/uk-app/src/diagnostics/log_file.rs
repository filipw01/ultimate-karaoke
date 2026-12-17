use std::backtrace::Backtrace;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{Local, NaiveDate, NaiveDateTime};
use log::{Level, LevelFilter, Log, Metadata, Record};

use super::without_secrets;
use crate::lock;

/// A day with an error repeating all night starts a new file instead of growing one without limit.
pub const FILE_BYTES: u64 = 10 * 1024 * 1024;
/// Of all days together; the oldest goes. So the logs never take more than 70 MB.
pub const KEPT_FILES: usize = 7;

/// The app's log: `app-2026-12-17.log` in the logs folder, then `app-2026-12-17_001.log` when that is full. Warnings go to
/// the terminal too. Passwords, PINs and signed addresses are masked ([`without_secrets`]).
pub struct AppLog {
    folder: PathBuf,
    file_bytes: u64,
    kept_files: usize,
    open: Mutex<Option<Open>>,
}

struct Open {
    name: LogName,
    file: File,
    bytes: u64,
}

/// In the order they are written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct LogName {
    day: NaiveDate,
    /// 0: the day's first.
    number: u32,
}

impl LogName {
    fn of(file: &Path) -> Option<Self> {
        let name = file.file_name()?.to_str()?.strip_prefix("app-")?.strip_suffix(".log")?;
        let (day, number) = name.split_once('_').unwrap_or((name, "0"));
        Some(Self { day: day.parse().ok()?, number: number.parse().ok()? })
    }

    fn file_name(self) -> String {
        match self.number {
            0 => format!("app-{}.log", self.day),
            number => format!("app-{}_{number:03}.log", self.day),
        }
    }
}

impl AppLog {
    pub fn new(folder: &Path) -> Self {
        Self::with_limits(folder, FILE_BYTES, KEPT_FILES)
    }

    pub fn with_limits(folder: &Path, file_bytes: u64, kept_files: usize) -> Self {
        Self { folder: folder.to_owned(), file_bytes, kept_files, open: Mutex::default() }
    }

    /// Everything logged from now on goes there. Nothing a program logs may stop it: without a file it goes on without one.
    pub fn start(self) {
        if log::set_boxed_logger(Box::new(self)).is_ok() {
            log::set_max_level(LevelFilter::Debug);
        }
    }

    /// `line`: as it goes into the file, but for the line's end.
    pub fn write(&self, at: NaiveDateTime, line: &str) -> io::Result<()> {
        let mut open = lock(&self.open);
        let is_full = |log: &Open| log.name.day != at.date() || log.bytes >= self.file_bytes;
        if open.as_ref().is_none_or(is_full) {
            *open = Some(self.next_file(at.date())?);
            self.remove_old();
        }
        let Some(Open { file, bytes, .. }) = &mut *open else { return Ok(()) };
        let line = format!("{line}\n");
        *bytes += line.len() as u64;
        file.write_all(line.as_bytes())
    }

    /// The day's newest, unless that is full.
    fn next_file(&self, day: NaiveDate) -> io::Result<Open> {
        let newest = logs_in(&self.folder).into_iter().map(|(name, _)| name).rfind(|name| name.day == day);
        let mut name = newest.unwrap_or(LogName { day, number: 0 });
        loop {
            let file = OpenOptions::new().create(true).append(true).open(self.folder.join(name.file_name()))?;
            let bytes = file.metadata()?.len();
            if bytes < self.file_bytes {
                return Ok(Open { name, file, bytes });
            }
            name.number += 1;
        }
    }

    fn remove_old(&self) {
        for (_, old) in logs_in(&self.folder).iter().rev().skip(self.kept_files) {
            let _ = fs::remove_file(old);
        }
    }
}

impl Log for AppLog {
    /// Other libraries only when something is wrong.
    fn enabled(&self, metadata: &Metadata) -> bool {
        let is_ours = ["ultimate_karaoke", "uk_"].iter().any(|name| metadata.target().starts_with(name));
        metadata.level() <= if is_ours { LevelFilter::Debug } else { LevelFilter::Warn }
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let now = Local::now().naive_local();
        let message = record.args().to_string();
        let message = without_secrets(&message);
        let line = format!("{} {:5} {}: {message}", now.format("%Y-%m-%d %H:%M:%S%.3f"), record.level(), record.target());
        if record.level() <= Level::Warn {
            // Not `eprintln!`: it panics where there is no terminal any more.
            let _ = writeln!(io::stderr(), "{line}");
        }
        let _ = self.write(now, &line);
    }

    fn flush(&self) {}
}

/// Oldest first. Other files in the folder are not ours.
fn logs_in(folder: &Path) -> Vec<(LogName, PathBuf)> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut logs: Vec<_> = files.filter_map(|file| Some((LogName::of(&file)?, file))).collect();
    logs.sort();
    logs
}

/// The one that is written into now, for Settings → "Today's log" and to choose it in its folder.
pub fn newest_log(folder: &Path) -> Option<PathBuf> {
    logs_in(folder).pop().map(|(_, file)| file)
}

/// A fault in the program (a panic, on any thread) goes into the log, with where it came from. `then`: for the window, which
/// may tell the user; it gets what happened, without the way there. Call it once, after [`AppLog::start`].
pub fn log_faults(then: impl Fn(&str) + Send + Sync + 'static) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |fault| {
        let thread = std::thread::current();
        let what = fault.to_string();
        log::error!("Fault in thread \"{}\": {what}\n{}", thread.name().unwrap_or("?"), Backtrace::force_capture());
        then(&without_secrets(&what));
        before(fault);
    }));
}
