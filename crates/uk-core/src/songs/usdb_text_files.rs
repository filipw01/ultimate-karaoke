//! The USDB song texts kept on disk: one readable file per song, `Artist - Title [id].txt`, so the folder makes sense
//! in a file manager and to other karaoke programs if USDB ever goes away. The id keeps names unique (USDB has many
//! versions of one song) and finds the file again. Older files are named "id.txt".

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::casing::parse_digits;

/// Which USDB song texts are kept on this computer beyond the ones loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UsdbTextsMode {
    /// Only songs that were loaded (each is kept once fetched).
    Loaded,
    /// Also every favourite.
    Favourites,
    /// The whole catalog.
    All,
}

/// In UTF-16 units, as Windows counts. Well under every file system's limit (255) — room for the folder path too.
pub const MAX_NAME_LENGTH: usize = 150;

pub fn file_name(id: i32, artist: &str, title: &str) -> String {
    let suffix = format!(" [{id}].txt");
    let mut name = clean(&format!("{} - {}", artist.trim(), title.trim()));
    let room = MAX_NAME_LENGTH - suffix.len();
    if name.encode_utf16().count() > room {
        name.truncate(byte_length_of_utf16_prefix(&name, room));
        name.truncate(name.trim_end().len());
    }

    name + &suffix
}

fn byte_length_of_utf16_prefix(text: &str, max_units: usize) -> usize {
    let mut units = 0;
    text.char_indices()
        .find(|(_, c)| {
            units += c.len_utf16();
            units > max_units
        })
        .map_or(text.len(), |(at, _)| at)
}

/// The song id in a file name of either form; `None` for other files.
pub fn id_of(file_name: &str) -> Option<i32> {
    let (stem, extension) = file_name.split_at_checked(file_name.len().checked_sub(4)?)?;
    if !extension.eq_ignore_ascii_case(".txt") {
        return None;
    }

    let id = stem.strip_suffix(']').and_then(|s| s.rsplit_once('[')).map_or(stem, |(_, id)| id);
    parse_digits(id)
}

/// A catalog song: its id and when it last changed on USDB (unix seconds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wanted {
    pub id: i32,
    pub usdb_mtime: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadPlan {
    /// To download, in order: favourites first.
    pub ids: Vec<i32>,
    /// How many texts the mode wants on disk — the 100 % of the progress.
    pub target: usize,
}

/// What to download for the mode: the wanted songs that are missing on disk or older than their last change on USDB.
/// `on_disk`: id → the file's last write (unix seconds).
pub fn to_fetch(
    catalog: impl IntoIterator<Item = Wanted>,
    on_disk: &HashMap<i32, i64>,
    mode: UsdbTextsMode,
    favourites: &HashSet<i32>,
) -> DownloadPlan {
    let wanted: Vec<Wanted> = match mode {
        UsdbTextsMode::Loaded => return DownloadPlan::default(),
        UsdbTextsMode::Favourites => catalog.into_iter().filter(|w| favourites.contains(&w.id)).collect(),
        UsdbTextsMode::All => catalog.into_iter().collect(),
    };
    let mut ids: Vec<i32> =
        wanted.iter().filter(|w| on_disk.get(&w.id).is_none_or(|&written| written < w.usdb_mtime)).map(|w| w.id).collect();
    ids.sort_by_key(|id| !favourites.contains(id));
    DownloadPlan { ids, target: wanted.len() }
}

/// Replaces the characters Windows, macOS or Linux refuse in a file name (and control characters).
fn clean(name: &str) -> String {
    const REFUSED: &str = "<>:\"/\\|?*";
    let cleaned: String = name.chars().map(|c| if c < ' ' || REFUSED.contains(c) { '_' } else { c }).collect();

    // Windows refuses a trailing dot or space.
    cleaned.trim_end_matches(['.', ' ']).to_owned()
}
