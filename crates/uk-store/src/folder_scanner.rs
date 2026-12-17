use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use uk_core::songs::Song;
use walkdir::{DirEntry, WalkDir};

use crate::chart_file::parse_chart;

/// How far a scan is: text files seen, and songs among them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanProgress {
    pub found: usize,
    pub parsed: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanError {
    /// The folder is not there, or disappeared during the scan (a drive pulled out).
    FolderMissing,
    Cancelled,
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FolderMissing => "the folder is not there",
            Self::Cancelled => "the scan was cancelled",
        })
    }
}

impl std::error::Error for ScanError {}

/// The headers of every `.txt` song in `folder` and its subfolders. Files that cannot be read are left out, and hidden
/// files and folders are not looked at.
pub fn scan_folder(
    source_id: &str,
    folder: &Path,
    mut on_progress: impl FnMut(ScanProgress),
    cancelled: &AtomicBool,
) -> Result<Vec<Song>, ScanError> {
    const REPORT_EVERY: usize = 50;

    let mut songs = Vec::new();
    let mut found = 0;
    // Links to folders are followed (walkdir notices when they lead in a circle).
    let entries = WalkDir::new(folder).follow_links(true).into_iter().filter_entry(|e| e.depth() == 0 || !is_hidden_entry(e));
    for entry in entries {
        if cancelled.load(Ordering::Relaxed) {
            return Err(ScanError::Cancelled);
        }

        let entry = match entry {
            Ok(entry) if entry.file_type().is_file() && is_text_file(entry.path()) => entry,
            Ok(_) => continue,
            Err(e) => {
                log::debug!("Skipping what cannot be read: {e}");
                continue;
            }
        };
        found += 1;
        match parse_chart(source_id, entry.path()) {
            Ok(song) => songs.extend(song),
            Err(e) => log::debug!("Skipping {}: {e}", entry.path().display()),
        }

        if found % REPORT_EVERY == 0 {
            on_progress(ScanProgress { found, parsed: songs.len() });
        }
    }

    if !folder.is_dir() {
        return Err(ScanError::FolderMissing);
    }

    on_progress(ScanProgress { found, parsed: songs.len() });
    log::info!("Scanned {}: {} songs from {found} txt files", folder.display(), songs.len());
    Ok(songs)
}

pub(crate) fn is_text_file(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
}

pub(crate) fn is_hidden_name(name: &std::ffi::OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}

fn is_hidden_entry(entry: &DirEntry) -> bool {
    is_hidden_name(entry.file_name()) || has_hidden_attribute(entry)
}

#[cfg(windows)]
fn has_hidden_attribute(entry: &DirEntry) -> bool {
    use walkdir::os::windows::MetadataExt;
    const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
    entry.metadata().is_ok_and(|file| file.file_attributes() & HIDDEN_OR_SYSTEM != 0)
}

#[cfg(not(windows))]
fn has_hidden_attribute(_: &DirEntry) -> bool {
    false
}
