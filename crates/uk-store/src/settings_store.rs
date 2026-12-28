use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;
use uk_core::settings::SettingsStore;
use uk_core::songs::StoreError;

/// One JSON file per document in the settings folder.
#[derive(Debug, Clone)]
pub struct JsonSettingsStore {
    folder: PathBuf,
}

impl JsonSettingsStore {
    /// `folder` exists ([`AppPaths::settings`](crate::AppPaths::settings)).
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn path_of(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.json"))
    }
}

impl SettingsStore for JsonSettingsStore {
    fn load<T: DeserializeOwned>(&self, name: &str, defaults: T) -> T {
        // A damaged file must never prevent the start: the user gets the defaults and the log says why.
        match read_document(&self.path_of(name)) {
            Ok(document) => document.unwrap_or(defaults),
            Err(e) => {
                log::warn!("Settings document {name} unreadable, using defaults: {e}");
                defaults
            }
        }
    }

    fn save<T: Serialize>(&self, name: &str, value: &T) -> Result<(), StoreError> {
        let json = serde_json::to_vec_pretty(value)?;
        write_private(&self.path_of(name), &json)?;
        Ok(())
    }
}

/// `None`: there is no such file, or it says `null`.
pub(crate) fn read_document<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, StoreError> {
    let json = match fs::read(path) {
        Ok(json) => json,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    Ok(serde_json::from_slice(json.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&json))?)
}

/// As [`write_atomically`], readable by this user only: one of the documents holds a password.
pub(crate) fn write_private(path: &Path, content: &[u8]) -> io::Result<()> {
    write_atomically(path, |file| {
        #[cfg(unix)]
        file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        file.write_all(content)
    })
}

/// Writes beside the target and renames, so a crash leaves the old file or the new one, never half of one.
pub(crate) fn write_atomically(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    let written = File::create(&temporary).and_then(|mut file| {
        write(&mut file)?;
        file.sync_all()
    });
    let replaced = written.and_then(|()| fs::rename(&temporary, path));
    if replaced.is_err() {
        let _ = fs::remove_file(&temporary);
    }

    replaced
}
