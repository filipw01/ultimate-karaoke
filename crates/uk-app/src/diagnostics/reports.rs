use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Where macOS writes a report when a program really crashes, for example in an audio thread: the app's own log stops before
/// that. `None` on other systems, where Settings show nothing about it.
pub fn crash_report_folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|_| cfg!(target_os = "macos"))?;
    Some(PathBuf::from(home).join("Library/Logs/DiagnosticReports"))
}

/// Those of `program` (the name of its file), the newest first.
pub fn crash_reports(folder: &Path, program: &str) -> Vec<PathBuf> {
    let is_its = |file: &PathBuf| {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        name.starts_with(program) && file.extension().is_some_and(|ending| ending == "ips" || ending == "crash")
    };
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut reports: Vec<PathBuf> = files.filter(is_its).collect();
    let written = |file: &PathBuf| file.metadata().and_then(|about| about.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    reports.sort_by_cached_key(|file| std::cmp::Reverse(written(file)));
    reports
}
