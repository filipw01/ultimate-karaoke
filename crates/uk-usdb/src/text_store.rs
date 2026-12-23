use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use uk_core::songs::{StoreError, UsdbCatalog, UsdbTextsMode, usdb_text_files};
use uk_store::documents::{Document, UsdbTextsDocument};
use uk_store::{JsonSettingsStore, read_chart};

use crate::changes::Changes;
use crate::file_move::move_file;

/// The USDB song texts on this computer: one readable file per song in a folder the host can choose, and which of them are
/// kept beyond the loaded ones ([`UsdbTextsMode`]). A file's last write is when it was fetched — older than the song's
/// last change on USDB means stale. The downloader writes here while songs are loaded.
pub struct UsdbTextStore {
    settings: JsonSettingsStore,
    catalog: Arc<dyn UsdbCatalog>,
    default_folder: PathBuf,
    state: Mutex<State>,
    changes: Changes,
}

struct State {
    document: UsdbTextsDocument,
    /// The file of each song. Listed on first use and after the folder changed.
    files: Option<HashMap<i32, PathBuf>>,
    /// Artist and title of each song, for the file names. Read on first use and after a sync.
    names: Option<HashMap<i32, (String, String)>>,
}

impl UsdbTextStore {
    /// `default_folder`: where they are unless the host chose a folder (`usdb/` in the app's cache).
    pub fn new(settings: JsonSettingsStore, default_folder: PathBuf, catalog: Arc<dyn UsdbCatalog>) -> Self {
        let state = State { document: UsdbTextsDocument::load(&settings), files: None, names: None };
        Self { settings, catalog, default_folder, state: Mutex::new(state), changes: Changes::new() }
    }

    pub(crate) fn changes(&self) -> &Changes {
        &self.changes
    }

    pub fn default_folder(&self) -> &Path {
        &self.default_folder
    }

    pub fn folder(&self) -> PathBuf {
        self.folder_of(&self.state().document)
    }

    pub fn is_default_folder(&self) -> bool {
        self.state().document.folder.is_none()
    }

    pub fn mode(&self) -> UsdbTextsMode {
        self.state().document.mode
    }

    /// The host paused the download in the background.
    pub fn is_paused(&self) -> bool {
        self.state().document.paused
    }

    pub fn set_mode(&self, mode: UsdbTextsMode) -> Result<(), StoreError> {
        self.change_document(|document| document.mode = mode)
    }

    pub fn set_paused(&self, paused: bool) -> Result<(), StoreError> {
        self.change_document(|document| document.paused = paused)
    }

    fn change_document(&self, change: impl FnOnce(&mut UsdbTextsDocument)) -> Result<(), StoreError> {
        {
            let mut state = self.state();
            let mut document = state.document.clone();
            change(&mut document);
            document.save(&self.settings)?;
            state.document = document;
        }

        self.changes.tell();
        Ok(())
    }

    /// The catalog was synced: titles may have changed (new files get the new name).
    pub(crate) fn refresh_names(&self) {
        self.state().names = None;
    }

    /// The file of a song; `None` if it was never fetched.
    pub fn path_of(&self, id: i32) -> Option<PathBuf> {
        self.files(&mut self.state()).get(&id).cloned()
    }

    /// Every song text on disk with when it was fetched (unix seconds).
    pub fn on_disk(&self) -> HashMap<i32, i64> {
        let files = self.files(&mut self.state()).clone();
        files.into_iter().filter_map(|(id, path)| Some((id, written_at(&path)?))).collect()
    }

    pub fn count(&self) -> usize {
        self.files(&mut self.state()).len()
    }

    /// The text of a song and when it was fetched, if it is on disk and readable.
    pub(crate) fn read(&self, id: i32) -> Option<(String, i64)> {
        let path = self.path_of(id)?;
        let written = written_at(&path)?;
        read_chart(&path).inspect_err(|e| log::warn!("Cannot read {}: {e}", path.display())).ok().map(|text| (text, written))
    }

    /// Keeps a fetched text under its readable name, instead of a file of the same song with an older name.
    pub fn write(&self, id: i32, txt: &str) -> io::Result<()> {
        let mut state = self.state();
        let folder = self.folder_of(&state.document);
        let name = match self.names(&mut state).get(&id) {
            Some((artist, title)) => usdb_text_files::file_name(id, artist, title),
            None => old_name(id),
        };
        let path = folder.join(name);
        fs::create_dir_all(&folder)?;
        // Written beside it and moved in: half a file must never look like a song.
        let mut part = path.as_os_str().to_owned();
        part.push(".part");
        fs::write(&part, txt)?;
        // First the old one: where letter case does not count, it can be the same file as the new one.
        if let Some(old) = self.files(&mut state).remove(&id).filter(|old| *old != path) {
            remove_if_there(&old)?;
        }

        fs::rename(&part, &path)?;
        self.files(&mut state).insert(id, path);
        Ok(())
    }

    /// Moves every song text to `folder` and keeps them there from now on. `None`: back to the default folder. Returns
    /// how many were moved. If one cannot be moved, all stay where they were.
    pub fn move_to(&self, folder: Option<PathBuf>) -> Result<usize, StoreError> {
        let target = folder.clone().unwrap_or_else(|| self.default_folder.clone());
        let name = folder.map(|folder| folder.into_os_string().into_string()).transpose();
        let name = name.map_err(|folder| format!("{} is not a valid name", folder.display()))?;
        let mut moved = Vec::new();
        {
            let mut state = self.state();
            fs::create_dir_all(&target)?;
            let files: Vec<PathBuf> = self.files(&mut state).values().cloned().collect();
            let document = UsdbTextsDocument { folder: name, ..state.document.clone() };
            let result = move_all(files, &target, &mut moved).and_then(|()| document.save(&self.settings));
            // The target may hold texts of before.
            state.files = None;
            if let Err(e) = result {
                for (from, to) in moved {
                    if let Err(e) = move_file(&to, &from) {
                        log::warn!("Could not move {} back: {e}", to.display());
                    }
                }

                return Err(e);
            }

            state.document = document;
        }

        log::info!("USDB song texts moved to {} ({} files)", target.display(), moved.len());
        self.changes.tell();
        Ok(moved.len())
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn folder_of(&self, document: &UsdbTextsDocument) -> PathBuf {
        document.folder.as_ref().map_or_else(|| self.default_folder.clone(), PathBuf::from)
    }

    fn files<'a>(&self, state: &'a mut State) -> &'a mut HashMap<i32, PathBuf> {
        if state.files.is_none() {
            let files = self.list(state);
            state.files = Some(files);
        }

        state.files.get_or_insert_default()
    }

    /// Files of the old form ("23775.txt") get their readable name on the way.
    fn list(&self, state: &mut State) -> HashMap<i32, PathBuf> {
        let mut files = HashMap::new();
        let mut renamed = 0;
        // No folder yet: nothing was fetched.
        let Ok(entries) = fs::read_dir(self.folder_of(&state.document)) else { return files };
        for path in entries.filter_map(|entry| Some(entry.ok()?.path())) {
            let Some((id, name)) = path.file_name().and_then(|n| n.to_str()).and_then(|n| Some((usdb_text_files::id_of(n)?, n)))
            else {
                continue;
            };
            let song = if name == old_name(id) { self.names(state).get(&id) } else { None };
            let readable = song.map(|(artist, title)| path.with_file_name(usdb_text_files::file_name(id, artist, title)));
            let kept = match readable {
                Some(readable) => match fs::rename(&path, &readable) {
                    Ok(()) => {
                        renamed += 1;
                        readable
                    }
                    Err(e) => {
                        log::warn!("Could not rename {}: {e}", path.display());
                        path
                    }
                },
                None => path,
            };
            files.insert(id, kept);
        }

        if renamed > 0 {
            log::info!("USDB song texts: {renamed} files renamed to \"Artist - Title [id].txt\"");
        }

        files
    }

    fn names<'a>(&self, state: &'a mut State) -> &'a HashMap<i32, (String, String)> {
        state.names.get_or_insert_with(|| {
            let catalog = self.catalog.all().unwrap_or_else(|e| {
                log::warn!("No names for the USDB song texts: {e}");
                Vec::new()
            });
            catalog.into_iter().map(|entry| (entry.song_id, (entry.artist, entry.title))).collect()
        })
    }
}

fn move_all(files: Vec<PathBuf>, target: &Path, moved: &mut Vec<(PathBuf, PathBuf)>) -> Result<(), StoreError> {
    for from in files {
        let to = target.join(from.file_name().unwrap_or_default());
        if from != to {
            move_file(&from, &to)?;
            moved.push((from, to));
        }
    }

    Ok(())
}

fn old_name(id: i32) -> String {
    format!("{id}.txt")
}

fn remove_if_there(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn written_at(path: &Path) -> Option<i64> {
    let written: SystemTime = fs::metadata(path).ok()?.modified().ok()?;
    i64::try_from(written.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()
}
