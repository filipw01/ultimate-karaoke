use serde::{Deserialize, Serialize};

use super::Song;

/// A still picture for a song in the preview / Game Player box, shown until the video plays.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SongPicture {
    /// Path of a local image.
    File(String),
    /// The thumbnail of this video (fetched and cached by the app).
    #[serde(rename = "youTubeThumbnail")]
    YouTubeThumbnail(String),
}

impl SongPicture {
    /// The song's picture, best first: its own cover, else the YouTube thumbnail when YouTube is the video source
    /// (USDB songs have no local files), else the background. A local video has no thumbnail: its own first frame is
    /// the fallback.
    pub fn candidates(song: &Song) -> Vec<Self> {
        let thumbnail = song.youtube_id.as_ref().filter(|_| !song.has_local_video());
        [Self::file(&song.cover_path), Self::youtube_thumbnail(thumbnail), Self::file(&song.background_path)]
            .into_iter()
            .flatten()
            .collect()
    }

    /// What fills the beamer while a song without video plays: the background, else the cover.
    pub fn backdrop_candidates(song: &Song) -> Vec<Self> {
        [Self::file(&song.background_path), Self::file(&song.cover_path)].into_iter().flatten().collect()
    }

    fn file(path: &Option<String>) -> Option<Self> {
        path.clone().filter(|p| !p.is_empty()).map(Self::File)
    }

    fn youtube_thumbnail(id: Option<&String>) -> Option<Self> {
        id.cloned().filter(|id| !id.is_empty()).map(Self::YouTubeThumbnail)
    }
}
