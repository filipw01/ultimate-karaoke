use std::sync::Mutex;
use std::time::{Duration, Instant};

use uk_core::localization::text;

use crate::{YtDlp, lock};

const PAUSE_EXPLAINED_AGAIN: Duration = Duration::from_secs(30 * 60);

/// What the host is told when a song does not load or stops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    Dialog {
        title: String,
        reasons: Vec<String>,
    },
    /// A short message that goes by itself.
    Toast {
        title: String,
        detail: String,
    },
}

/// Decides between the two. YouTube's "not a bot" pause hits every song for an hour or so: it gets one dialog, then a
/// toast for each further song.
#[derive(Default)]
pub struct YouTubeErrors {
    pause_explained: Mutex<Option<Instant>>,
}

impl YouTubeErrors {
    /// `yt_dlp_may_help` and `youtube_paused` are `uk-media`'s `PlaybackError`'s; `reasons` are its words.
    pub fn show(
        &self,
        title: &str,
        mut reasons: Vec<String>,
        yt_dlp_may_help: bool,
        youtube_paused: bool,
        yt_dlp: &YtDlp,
        now: Instant,
    ) -> Shown {
        if !youtube_paused {
            if yt_dlp_may_help {
                reasons.push(yt_dlp.hint());
            }
            return Shown::Dialog { title: title.to_owned(), reasons };
        }

        let mut explained = lock(&self.pause_explained);
        if explained.is_some_and(|at| now.duration_since(at) < PAUSE_EXPLAINED_AGAIN) {
            let english = "Songs from your own folders still work — the app tries YouTube again by itself.";
            return Shown::Toast {
                title: text::get("youtube.paused_toast", "YouTube is still paused"),
                detail: text::get("youtube.paused_toast_detail", english),
            };
        }
        *explained = Some(now);
        Shown::Dialog { title: text::get("youtube.paused_title", "YouTube is paused for a while"), reasons }
    }
}
