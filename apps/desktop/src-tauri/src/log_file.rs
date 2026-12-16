//! The app's log: one file per day in the logs folder, the last seven kept, and warnings on the terminal too.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

use chrono::Local;
use log::{LevelFilter, Log, Metadata, Record};

const KEPT_DAYS: usize = 7;

struct DayLog {
    folder: PathBuf,
    today: Mutex<Option<(String, File)>>,
}

/// Nothing a program logs may stop it: without a log file it goes on without one.
pub fn start(folder: &Path) {
    remove_old(folder);
    let logger = DayLog { folder: folder.into(), today: Mutex::default() };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
}

impl DayLog {
    fn write(&self, day: &str, line: &str) -> io::Result<()> {
        let mut today = self.today.lock().unwrap_or_else(|e| e.into_inner());
        if today.as_ref().is_none_or(|(open, _)| open != day) {
            let file = OpenOptions::new().create(true).append(true).open(self.folder.join(format!("app-{day}.log")))?;
            *today = Some((day.into(), file));
        }
        today.as_mut().map_or(Ok(()), |(_, file)| file.write_all(line.as_bytes()))
    }
}

impl Log for DayLog {
    fn enabled(&self, metadata: &Metadata) -> bool {
        // Other libraries only when something is wrong.
        let ours = ["ultimate_karaoke", "uk_"].iter().any(|name| metadata.target().starts_with(name));
        metadata.level() <= if ours { LevelFilter::Info } else { LevelFilter::Warn }
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let now = Local::now();
        let line = format!("{} {:5} {}: {}\n", now.format("%H:%M:%S%.3f"), record.level(), record.target(), record.args());
        if record.level() <= LevelFilter::Warn {
            eprint!("{line}");
        }
        let _ = self.write(&now.format("%Y-%m-%d").to_string(), &line);
    }

    fn flush(&self) {}
}

fn remove_old(folder: &Path) {
    let names = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let is_ours = |path: &PathBuf| {
        path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("app-") && n.to_string_lossy().ends_with(".log"))
    };
    let mut logs: Vec<PathBuf> = names.filter(is_ours).collect();
    logs.sort();
    for old in logs.iter().rev().skip(KEPT_DAYS) {
        let _ = fs::remove_file(old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_last_days_and_other_files() {
        let folder = tempfile::tempdir().unwrap();
        for day in 1..=9 {
            fs::write(folder.path().join(format!("app-2026-12-0{day}.log")), "").unwrap();
        }
        fs::write(folder.path().join("notes.txt"), "").unwrap();
        remove_old(folder.path());
        let mut left: Vec<String> =
            fs::read_dir(folder.path()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left.len(), KEPT_DAYS + 1);
        assert_eq!(left[0], "app-2026-12-03.log");
    }
}
