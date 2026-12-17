//! What keeps YouTube songs playing, ported from Ultrastar DJ's `YtDlpService`, `YtDlpUpdater` and `ThumbnailService`
//! (see `PORTING.md`).
//!
//! - [`YtDlp`]: which yt-dlp runs, whether there is a newer one, and the update.
//! - [`YouTubeErrors`]: what the DJ is told when a song fails: with a hint at the update, and YouTube's pause only once.
//! - [`Thumbnails`]: YouTube's pictures of the videos, kept on disk.
//!
//! `uk-media` runs yt-dlp. It asks [`YtDlp::program`] before every lookup, through the app.

mod errors;
mod thumbnails;
mod updater;
mod yt_dlp;

pub use errors::{Shown, YouTubeErrors};
pub use thumbnails::Thumbnails;
pub use updater::{Installed, UpdateError, YtDlpUpdater, version_of};
pub use yt_dlp::{News, YtDlp, YtDlpStatus};

use std::error::Error;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// "error sending request" says nothing; the innermost cause does ("connection refused").
fn innermost(error: &dyn Error) -> String {
    let mut cause = error;
    while let Some(deeper) = cause.source() {
        cause = deeper;
    }
    cause.to_string()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
