use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Song, SongIds, UsdbCatalogEntry};
use crate::casing::lower_str;

/// What the host marked on a song. `artist` / `title` are kept so a local song's mark finds it again after its folder
/// moved (a local song's id contains its path).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SongMark {
    pub song_id: String,
    pub artist: String,
    pub title: String,
    pub favourite: bool,
    pub broken: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Never offered to guests, hidden from the host's library unless shown, and loading it asks first.
    pub blacklisted: bool,
}

impl SongMark {
    /// Nothing left worth keeping.
    pub fn is_empty(&self) -> bool {
        !self.favourite && !self.broken && !self.blacklisted && self.note.as_deref().unwrap_or_default().trim().is_empty()
    }
}

/// All marks, by song id.
#[derive(Debug, Clone, Default)]
pub struct SongMarks {
    by_id: BTreeMap<String, SongMark>,
    favourite_ids: SongIds,
    broken_ids: SongIds,
    blacklisted_ids: SongIds,
}

impl SongMarks {
    /// Of two marks for one song the last counts.
    pub fn new(marks: impl IntoIterator<Item = SongMark>) -> Self {
        let by_id = marks.into_iter().filter(|m| !m.is_empty()).map(|m| (m.song_id.clone(), m)).collect();
        let mut marks = Self { by_id, ..Self::default() };
        marks.rebuild();
        marks
    }

    /// Ordered by song id.
    pub fn all(&self) -> impl ExactSizeIterator<Item = &SongMark> {
        self.by_id.values()
    }

    pub fn favourite_ids(&self) -> &SongIds {
        &self.favourite_ids
    }

    pub fn broken_ids(&self) -> &SongIds {
        &self.broken_ids
    }

    pub fn blacklisted_ids(&self) -> &SongIds {
        &self.blacklisted_ids
    }

    pub fn of(&self, song: &Song) -> Option<&SongMark> {
        self.by_id.get(&song.id)
    }

    /// Changes this song's mark (created if missing); an empty mark is removed. Returns the mark, or `None`.
    pub fn set(&mut self, song: &Song, change: impl FnOnce(&mut SongMark)) -> Option<&SongMark> {
        let mut mark = self.by_id.remove(&song.id).unwrap_or_default();
        change(&mut mark);
        mark.song_id = song.id.clone();
        mark.artist = song.artist.clone();
        mark.title = song.title.clone();
        if !mark.is_empty() {
            self.by_id.insert(song.id.clone(), mark);
        }

        self.rebuild();
        self.of(song)
    }

    /// Local marks whose song is gone move to a song of the same source with the same artist and title that has no
    /// mark yet (the folder inside the source was moved or renamed). Never across sources: a source switched off takes
    /// its songs out of the library, and its marks must wait for them, not jump to a copy elsewhere. USDB marks never
    /// move: their ids are stable. Returns whether anything moved.
    pub fn reattach(&mut self, library: &[Song]) -> bool {
        let present: HashSet<&str> = library.iter().map(|s| s.id.as_str()).collect();
        let orphans: Vec<String> = self
            .by_id
            .keys()
            .filter(|id| !present.contains(id.as_str()) && source_of(id) != UsdbCatalogEntry::SOURCE_ID)
            .cloned()
            .collect();
        if orphans.is_empty() {
            return false;
        }

        let mut unmarked: HashMap<SongKey, Vec<&Song>> = HashMap::new();
        // In reverse, so `pop` gives the songs in library order.
        for s in library.iter().rev().filter(|s| s.usdb_id.is_none() && !self.by_id.contains_key(&s.id)) {
            unmarked.entry(song_key(&s.source_id, &s.artist, &s.title)).or_default().push(s);
        }

        let mut moved = false;
        for id in orphans {
            let mark = &self.by_id[&id];
            let Some(song) = unmarked.get_mut(&song_key(source_of(&id), &mark.artist, &mark.title)).and_then(Vec::pop) else {
                continue;
            };
            let mark = SongMark { song_id: song.id.clone(), ..mark.clone() };
            self.by_id.remove(&id);
            self.by_id.insert(song.id.clone(), mark);
            moved = true;
        }

        if moved {
            self.rebuild();
        }

        moved
    }

    fn rebuild(&mut self) {
        let ids = |marked: fn(&SongMark) -> bool| {
            Arc::new(self.by_id.values().filter(|m| marked(m)).map(|m| m.song_id.clone()).collect())
        };
        self.favourite_ids = ids(|m| m.favourite);
        self.broken_ids = ids(|m| m.broken);
        self.blacklisted_ids = ids(|m| m.blacklisted);
    }
}

/// Source, artist and title, without case: what a local song is found by after its folder moved.
pub(crate) type SongKey = (String, String, String);

pub(crate) fn song_key(source_id: &str, artist: &str, title: &str) -> SongKey {
    (source_id.to_owned(), lower_str(artist.trim()), lower_str(title.trim()))
}

/// Song ids are "{source_id}::{…}".
pub(crate) fn source_of(song_id: &str) -> &str {
    song_id.split_once("::").map_or("", |(source, _)| source)
}
