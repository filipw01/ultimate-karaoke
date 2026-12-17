use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use uk_core::songbook::SongbookCatalog;
use uk_core::songs::Song;
use uk_songbook::LibraryVersion;

use super::host::{Marks, SongLibrary};

/// What guests can ask for: songs that can be played now, and play well.
pub struct Offer {
    version: LibraryVersion,
    /// Broken, blacklisted or not loadable.
    withheld: Mutex<Arc<HashSet<String>>>,
    songs: Mutex<Option<Arc<Songs>>>,
}

/// The library at one moment, with the songs found by id.
pub struct Songs {
    all: Arc<Vec<Song>>,
    by_id: HashMap<String, usize>,
}

impl Songs {
    pub fn find(&self, id: &str) -> Option<&Song> {
        self.by_id.get(id).map(|&at| &self.all[at])
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }
}

impl Offer {
    pub fn new(marks: &Marks) -> Self {
        Self { version: LibraryVersion::new(), withheld: Mutex::new(Arc::new(withheld(marks))), songs: Mutex::default() }
    }

    pub fn version(&self) -> u64 {
        self.version.get()
    }

    pub fn library_changed(&self) {
        self.version.changed();
    }

    pub fn marks_changed(&self, marks: &Marks) {
        let now = withheld(marks);
        let mut before = lock(&self.withheld);
        if **before != now {
            *before = Arc::new(now);
            self.version.changed();
        }
    }

    pub fn catalog(&self, library: &impl SongLibrary) -> SongbookCatalog {
        let (songs, withheld) = (library.songs(), lock(&self.withheld).clone());
        let mut sources = HashMap::new();
        let playable = songs.iter().filter(|song| match sources.get(&song.source_id) {
            Some(&there) => there,
            None => *sources.entry(&song.source_id).or_insert(library.is_available(&song.source_id)),
        });
        SongbookCatalog::build(playable, &withheld)
    }

    pub fn songs(&self, library: &impl SongLibrary) -> Arc<Songs> {
        let all = library.songs();
        let mut known = lock(&self.songs);
        match &*known {
            Some(songs) if Arc::ptr_eq(&songs.all, &all) => songs.clone(),
            _ => {
                let by_id = all.iter().enumerate().map(|(at, song)| (song.id.clone(), at)).collect();
                known.insert(Arc::new(Songs { all, by_id })).clone()
            }
        }
    }

    /// `None`: no such song, or guests do not get it now.
    pub fn playable(&self, library: &impl SongLibrary, id: &str) -> Option<Song> {
        let songs = self.songs(library);
        let song = songs.find(id).filter(|song| library.is_available(&song.source_id))?;
        (!lock(&self.withheld).contains(id)).then(|| song.clone())
    }
}

fn withheld(marks: &Marks) -> HashSet<String> {
    [&marks.broken, &marks.blacklisted, &marks.failed].into_iter().flatten().cloned().collect()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
