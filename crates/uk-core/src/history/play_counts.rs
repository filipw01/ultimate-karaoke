use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::Performance;
use crate::songs::{Song, SongKey, UsdbCatalogEntry, song_key, source_of};

/// Plays per song id, shared without copying. Songs never played are absent.
pub type PlayCounts = Arc<HashMap<String, usize>>;

/// How often each library song was played ([`Performance::counts_as_play`]): the library's Plays column. Plays recorded
/// under a local song's old id (its folder was moved or renamed inside the same source) count for the song of that source
/// with the same artist and title, as the host's marks do. Never across sources: the same song from another source is a song
/// of its own.
pub fn play_counts<'a>(history: impl IntoIterator<Item = &'a Performance>, library: &[Song]) -> PlayCounts {
    let plays: Vec<&Performance> = history.into_iter().filter(|p| p.counts_as_play()).collect();
    let mut counts = HashMap::new();
    if plays.is_empty() {
        return Arc::new(counts);
    }

    let present: HashSet<&str> = library.iter().map(|s| s.id.as_str()).collect();
    let mut moved: Option<HashMap<SongKey, &str>> = None;
    for play in plays {
        let mut id = play.song_id.as_str();
        let source = source_of(id);
        if !present.contains(id) && source != UsdbCatalogEntry::SOURCE_ID {
            let moved = moved.get_or_insert_with(|| local_songs(library));
            id = moved.get(&song_key(source, &play.artist, &play.title)).copied().unwrap_or(id);
        }

        *counts.entry(id.to_owned()).or_default() += 1;
    }

    Arc::new(counts)
}

/// Of two songs with the same source, artist and title the first.
fn local_songs(library: &[Song]) -> HashMap<SongKey, &str> {
    let local = library.iter().rev().filter(|s| s.usdb_id.is_none());
    local.map(|s| (song_key(&s.source_id, &s.artist, &s.title), s.id.as_str())).collect()
}
