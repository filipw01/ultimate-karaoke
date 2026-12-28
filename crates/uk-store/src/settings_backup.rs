//! Backup of what cannot be rebuilt: the settings documents (players and mics, outputs and latency, sources, songbook, app
//! settings, song marks) as one zip. Left out are the song index, the USDB catalog, cache and logs (a scan and a sync
//! rebuild them), the USDB login (its password is plain text, and a backup on a stick must not hold it), the secrets of
//! the phones that are microphones, and the last party's queue and requests.
//!
//! A restore is staged and applied at the next start, before anything loads its settings: the running app would otherwise
//! save over the restored files on its way out.

use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use chrono::{SecondsFormat, Utc};
use uk_core::localization::text;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::settings_store::{write_atomically, write_private};

/// The file that makes a zip a backup: what is written, and the name in backups made before 2026-12-24.
pub const MANIFEST_NAMES: [&str; 2] = ["ultimate-karaoke-backup.json", "ultrastar-dj-backup.json"];
const PENDING_FOLDER: &str = "restore-pending";
const EXCLUDED: [&str; 3] = ["usdb.json", "party.json", "phone-keys.json"];

/// Why a file cannot be restored; prints as a sentence for the host.
#[derive(Debug)]
pub enum RestoreError {
    NotABackup,
    /// Folders, or files that are no settings documents.
    UnexpectedFiles,
    Unreadable(String),
}

impl fmt::Display for RestoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&match self {
            Self::NotABackup => text::get("backup.not_a_backup", "This zip is not a backup of Ultimate Karaoke."),
            Self::UnexpectedFiles => text::get("backup.unexpected_files", "This backup holds unexpected files."),
            Self::Unreadable(why) => {
                text::format("backup.unreadable", "The backup could not be read: {0}", &[why.as_str().into()])
            }
        })
    }
}

impl std::error::Error for RestoreError {}

/// Writes the backup. Returns how many settings documents it holds.
pub fn create(settings_folder: &Path, zip_path: &Path) -> io::Result<usize> {
    let documents: Vec<PathBuf> = json_files(settings_folder)?
        .into_iter()
        .filter(|path| !EXCLUDED.iter().any(|name| path.file_name().is_some_and(|f| f.eq_ignore_ascii_case(name))))
        .collect();
    write_atomically(zip_path, |file| {
        let mut zip = ZipWriter::new(file);
        for path in &documents {
            zip.start_file(path.file_name().unwrap_or_default().to_string_lossy(), SimpleFileOptions::default())?;
            zip.write_all(&fs::read(path)?)?;
        }

        zip.start_file(MANIFEST_NAMES[0], SimpleFileOptions::default())?;
        let manifest = serde_json::json!({
            "app": "Ultimate Karaoke",
            "createdUtc": Utc::now().to_rfc3339_opts(SecondsFormat::Micros, true),
            "documents": documents.len(),
        });
        zip.write_all(manifest.to_string().as_bytes())?;
        zip.finish()?;
        Ok(())
    })?;
    Ok(documents.len())
}

/// Checks the zip and stages its documents for the next start.
pub fn stage(zip_path: &Path, settings_folder: &Path) -> Result<(), RestoreError> {
    let unreadable = |e: &dyn fmt::Display| RestoreError::Unreadable(e.to_string());
    let file = fs::File::open(zip_path).map_err(|e| unreadable(&e))?;
    let mut zip = ZipArchive::new(file).map_err(|e| unreadable(&e))?;
    if MANIFEST_NAMES.iter().all(|name| zip.index_for_name(name).is_none()) {
        return Err(RestoreError::NotABackup);
    }

    let mut documents = Vec::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| unreadable(&e))?;
        let name = entry.name().map_err(|e| unreadable(&e))?.into_owned();
        if MANIFEST_NAMES.contains(&name.as_str()) {
            continue;
        }

        // Plain file names only: nothing may land outside the settings folder.
        if name.contains(['/', '\\', ':']) || !is_json(Path::new(&name)) {
            return Err(RestoreError::UnexpectedFiles);
        }

        let mut content = Vec::new();
        entry.read_to_end(&mut content).map_err(|e| unreadable(&e))?;
        documents.push((name, content));
    }

    stage_documents(&documents, settings_folder).map_err(|e| unreadable(&e))
}

fn stage_documents(documents: &[(String, Vec<u8>)], settings_folder: &Path) -> io::Result<()> {
    // Under its final name only when complete, so that half a backup is never applied.
    let incomplete = settings_folder.join(format!("{PENDING_FOLDER}.tmp"));
    let pending = settings_folder.join(PENDING_FOLDER);
    remove_folder(&incomplete)?;
    fs::create_dir(&incomplete)?;
    for (name, content) in documents {
        fs::write(incomplete.join(name), content)?;
    }

    remove_folder(&pending)?;
    fs::rename(&incomplete, &pending)
}

/// At startup, before the settings are read: moves a staged restore into place. Returns how many documents.
pub fn apply_pending(settings_folder: &Path) -> io::Result<usize> {
    let pending = settings_folder.join(PENDING_FOLDER);
    if !pending.is_dir() {
        return Ok(0);
    }

    // If this stops halfway, the folder is still there and the next start does it again.
    let documents = json_files(&pending)?;
    for path in &documents {
        let content = fs::read(path)?;
        write_private(&settings_folder.join(path.file_name().unwrap_or_default()), &content)?;
    }

    fs::remove_dir_all(&pending)?;
    Ok(documents.len())
}

fn json_files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)?.map(|entry| Ok(entry?.path())).collect::<io::Result<_>>()?;
    files.retain(|path| is_json(path) && path.is_file());
    files.sort();
    Ok(files)
}

fn is_json(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
}

fn remove_folder(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
