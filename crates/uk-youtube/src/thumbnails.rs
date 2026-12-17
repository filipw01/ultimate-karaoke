use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use uk_core::songs::youtube_id;
use uk_http::reqwest;

use crate::innermost;

const SERVER: &str = "https://i.ytimg.com";
const TIMEOUT: Duration = Duration::from_secs(10);

/// YouTube's pictures of the videos, kept as `<id>.jpg` in a folder, so that they show offline the next time. 320×180,
/// the smallest without black bars.
pub struct Thumbnails {
    http: reqwest::Client,
    server: String,
    folder: PathBuf,
    /// Two requests for one picture must not write the same file.
    downloads: AtomicU64,
}

impl Thumbnails {
    /// `folder`: `thumbs/` in `AppPaths::cache`.
    pub fn new(folder: PathBuf) -> reqwest::Result<Self> {
        Self::at(folder, SERVER)
    }

    /// Another server. Tests use this: they must never ask YouTube.
    pub fn at(folder: PathBuf, server: &str) -> reqwest::Result<Self> {
        let http = uk_http::client().timeout(TIMEOUT).build()?;
        Ok(Self { http, server: server.to_owned(), folder, downloads: AtomicU64::new(0) })
    }

    /// The picture on this computer, fetched if it is not there yet. `None` when it cannot be had.
    pub async fn get(&self, video_id: &str) -> Option<PathBuf> {
        // It becomes part of a path and of an address. A song's `#YOUTUBE` may hold anything.
        if youtube_id::try_extract(video_id) != Some(video_id) {
            return None;
        }

        let path = self.folder.join(format!("{video_id}.jpg"));
        if path.is_file() {
            return Some(path);
        }
        match self.fetch(video_id, &path).await {
            Ok(()) => Some(path),
            Err(error) => {
                log::debug!("No thumbnail for {video_id}: {}", innermost(&*error));
                None
            }
        }
    }

    async fn fetch(&self, video_id: &str, path: &PathBuf) -> Result<(), Box<dyn Error + Send + Sync>> {
        let address = format!("{}/vi/{video_id}/mqdefault.jpg", self.server);
        let picture = self.http.get(address).send().await?.error_for_status()?.bytes().await?;
        tokio::fs::create_dir_all(&self.folder).await?;
        // Under another name first: nobody may find half a picture.
        let number = self.downloads.fetch_add(1, Ordering::Relaxed);
        let temporary = self.folder.join(format!("{video_id}.{number}.tmp"));
        tokio::fs::write(&temporary, picture).await?;
        tokio::fs::rename(temporary, path).await?;
        Ok(())
    }
}
