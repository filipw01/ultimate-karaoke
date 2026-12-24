use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::casing::{case_key, cmp_ignore_case};
use crate::songs::Song;
use crate::songs::value_list::{self, GENRE_SEPARATORS, LANGUAGE_SEPARATORS};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongbookEntry {
    /// [`Song::id`] — what a request names.
    pub id: String,
    pub title: String,
    pub artist: String,
    /// Release year, 0 = unknown.
    pub year: i32,
    /// Indexes into [`SongbookCatalog::languages`].
    pub languages: Vec<usize>,
    /// Indexes into [`SongbookCatalog::genres`].
    pub genres: Vec<usize>,
    /// USDB popularity 1–4, 0 = not rated (local songs, few views).
    pub stars: i32,
    /// From the USDB catalog (played from YouTube).
    pub usdb: bool,
    /// Known for local songs with a YouTube link; USDB songs fetch theirs on demand.
    #[serde(rename = "youTubeId")]
    pub youtube_id: Option<String>,
    /// Two voices — guests see that the song has two vocal parts.
    #[serde(default)]
    pub duet: bool,
    #[serde(default)]
    pub voice_names: [Option<String>; 2],
    /// Names its cover's present picture. `None`: it has none, or the app has not looked ([`SongbookCatalog::build`] does not).
    #[serde(default)]
    pub cover: Option<String>,
}

/// The library as guests' phones get it — once, then they search and filter locally, so the party does not send a request
/// per keystroke. Languages and genres are listed once and referenced by index (the payload stays small: ~30,000 songs ≈
/// 0.5 MB compressed). Sorted by artist, then title, like the host's library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongbookCatalog {
    pub languages: Vec<String>,
    pub genres: Vec<String>,
    pub songs: Vec<SongbookEntry>,
}

impl SongbookCatalog {
    /// - `songs`: what can be played now.
    /// - `not_offered`: song ids guests do not get: marked broken, or could not be loaded.
    pub fn build<'a>(songs: impl IntoIterator<Item = &'a Song>, not_offered: &HashSet<String>) -> Self {
        let mut offered: Vec<&Song> = songs.into_iter().filter(|s| !not_offered.contains(&s.id)).collect();
        offered.sort_by(|a, b| cmp_ignore_case(&a.artist, &b.artist).then_with(|| cmp_ignore_case(&a.title, &b.title)));

        let languages = value_list::distinct(offered.iter().map(|s| s.language.as_deref()), LANGUAGE_SEPARATORS);
        let genres = value_list::distinct(offered.iter().map(|s| s.genre.as_deref()), GENRE_SEPARATORS);
        let language_index = index(&languages);
        let genre_index = index(&genres);

        let songs = offered
            .into_iter()
            .map(|s| SongbookEntry {
                id: s.id.clone(),
                title: s.title.clone(),
                artist: s.artist.clone(),
                year: s.year.unwrap_or(0),
                languages: indexes(s.language.as_deref(), LANGUAGE_SEPARATORS, &language_index),
                genres: indexes(s.genre.as_deref(), GENRE_SEPARATORS, &genre_index),
                stars: s.stars().unwrap_or(0),
                usdb: s.usdb_id.is_some(),
                youtube_id: s.youtube_id.clone().filter(|id| !id.is_empty()),
                duet: s.is_duet,
                voice_names: std::array::from_fn(|i| s.voice_name(i).map(str::to_owned)),
                cover: None,
            })
            .collect();
        Self { languages, genres, songs }
    }
}

fn index(values: &[String]) -> HashMap<String, usize> {
    values.iter().enumerate().map(|(i, v)| (case_key(v), i)).collect()
}

fn indexes(list: Option<&str>, separators: &[char], index: &HashMap<String, usize>) -> Vec<usize> {
    let mut found = Vec::new();
    for i in value_list::split(list, separators).map(|v| index[&case_key(v)]) {
        if !found.contains(&i) {
            found.push(i);
        }
    }

    found
}
