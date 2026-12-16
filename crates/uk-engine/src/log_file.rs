//! `engine.log` in the data folder: what the engine prints, from all its starts.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const LARGE_BYTES: u64 = 5_000_000;

pub fn log_path(data_dir: &Path) -> PathBuf {
    data_dir.join("engine.log")
}

/// Opens the log to append, and tells where this start begins. A large one is kept once as `engine.log.1`.
pub fn open(data_dir: &Path) -> io::Result<(File, u64)> {
    let path = log_path(data_dir);
    if fs::metadata(&path).is_ok_and(|m| m.len() > LARGE_BYTES) {
        fs::rename(&path, path.with_extension("log.1"))?;
    }
    let mut log = OpenOptions::new().create(true).append(true).open(path)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    writeln!(log, "\n--- engine start (t={now}) ---")?;
    let start = log.metadata()?.len();
    Ok((log, start))
}

/// The last lines of the log: why an engine is gone.
pub fn log_tail(data_dir: &Path) -> String {
    log_since(data_dir, 0)
}

/// The last 20 lines written since `start`.
pub fn log_since(data_dir: &Path, start: u64) -> String {
    let bytes = fs::read(log_path(data_dir)).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes[(start as usize).min(bytes.len())..]);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(20)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_log_is_put_aside_once() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(log_path(dir.path()), vec![b'x'; LARGE_BYTES as usize + 1]).unwrap();
        let (mut log, start) = open(dir.path()).unwrap();
        writeln!(log, "hello").unwrap();
        assert_eq!(fs::metadata(dir.path().join("engine.log.1")).unwrap().len(), LARGE_BYTES + 1);
        assert_eq!(log_since(dir.path(), start), "hello");
    }
}
