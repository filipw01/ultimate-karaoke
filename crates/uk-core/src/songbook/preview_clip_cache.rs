//! The phone preview clips kept in the app's cache folder: one file per media and start, so a clip is made once and every
//! phone after that gets the file. The folder is held under a size cap by dropping the clips used longest ago.

use chrono::{DateTime, Utc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedClip {
    /// File name in the clip folder.
    pub name: String,
    pub bytes: u64,
    /// When it was made or last given to a phone.
    pub last_used: DateTime<Utc>,
}

/// The folder's cap: about 550 clips of 30 s at 96 kbit/s (360 KB each).
pub const CAP_BYTES: u64 = 200 * 1024 * 1024;

/// How clips are made (length, format, bit rate, fades). Part of every name: a change makes the old clips unused, and the
/// cap clears them out over time.
const RECIPE: &str = "30s-mp3-96k-fade-1";

/// The clip's file name: a hash of what it is made from and where it starts, so a changed song file or another start gets
/// a new clip.
///
/// - `source_identity`: names the media and its version. For files their paths, sizes and change times; for YouTube the
///   video's id.
/// - `file_start_sec`: where the clip starts in that media (kept to a tenth).
pub fn file_name(source_identity: &str, file_start_sec: f64) -> String {
    format!("{:032x}.mp3", stable_hash(&format!("{RECIPE}|{source_identity}|{file_start_sec:.1}")))
}

/// FNV-1a: it is the same in every version of the app, and nobody has to be kept from guessing it.
pub fn stable_hash(text: &str) -> u128 {
    let mix = |hash: u128, byte: u8| (hash ^ u128::from(byte)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    text.bytes().fold(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d, mix)
}

/// Which clips to delete so the rest fit under `cap_bytes`: the ones used longest ago first. The most recently used clip
/// always stays, because it is the one a phone is about to get.
pub fn to_delete(clips: &[CachedClip], cap_bytes: u64) -> Vec<&str> {
    let mut total_bytes: u64 = clips.iter().map(|c| c.bytes).sum();
    let mut oldest_first: Vec<&CachedClip> = clips.iter().collect();
    oldest_first.sort_by(|a, b| a.last_used.cmp(&b.last_used).then_with(|| a.name.cmp(&b.name)));
    oldest_first.pop();
    let mut delete = vec![];
    for clip in oldest_first {
        if total_bytes <= cap_bytes {
            break;
        }

        delete.push(clip.name.as_str());
        total_bytes -= clip.bytes;
    }

    delete
}
