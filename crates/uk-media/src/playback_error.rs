use uk_core::localization::text;

use crate::player::TOO_SLOW;
use crate::youtube::{BOT_MARKER, REFUSED_MARKER};

/// A playback failure in words a host understands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackError {
    /// One plain sentence for the error dialog.
    pub reason: String,
    /// The raw message, verbatim, for "Show details" and bug reports.
    pub details: String,
    /// The video itself is the problem (removed, private, age-restricted, blocked): it fails again tomorrow, so the
    /// library marks the song. Connection trouble, YouTube refusing streams or a missing yt-dlp are not.
    pub song_problem: bool,
    /// What a newer yt-dlp usually fixes. The app then points the host to Settings → YouTube.
    pub yt_dlp_may_help: bool,
    /// YouTube's "not a bot" check: it pauses this computer's YouTube for a while after many songs. Not the song's
    /// fault, and a newer yt-dlp does not end it; the app shows it once instead of an error per song.
    pub youtube_paused: bool,
}

struct Known {
    patterns: &'static [&'static str],
    /// Key of the translation; empty: English only.
    key: &'static str,
    english: &'static str,
    song_problem: bool,
    yt_dlp_may_help: bool,
}

const fn known(patterns: &'static [&'static str], key: &'static str, english: &'static str) -> Known {
    Known { patterns, key, english, song_problem: false, yt_dlp_may_help: false }
}

const fn of_the_song(k: Known) -> Known {
    Known { song_problem: true, ..k }
}

const fn for_yt_dlp(k: Known) -> Known {
    Known { yt_dlp_may_help: true, ..k }
}

const BOT: &str = "error.bot";

/// The first that fits counts.
#[rustfmt::skip]
const KNOWN: [Known; 11] = [
    of_the_song(known(&["confirm your age"], "error.age",
        "This video is age-restricted on YouTube and cannot be played without a YouTube login.")),
    known(&[BOT_MARKER], BOT,
        "YouTube has paused playback from this computer for a while (a \"not a bot\" check after many songs). It passes by itself, usually within an hour or two — the app tries again every few minutes. Songs from your own folders still work."),
    of_the_song(known(&["private video", "this video is private"], "error.private", "This video is private on YouTube.")),
    of_the_song(known(&["in your country", "geo restrict"], "error.country", "This video is blocked in your country.")),
    of_the_song(known(&["copyright"], "", "This video was blocked on YouTube for copyright reasons.")),
    of_the_song(known(&["video unavailable", "this video is unavailable", "has been removed", "account associated with this video has been terminated"],
        "error.unavailable", "This video is no longer available on YouTube.")),
    known(&["unable to download webpage", "nodename nor servname", "failed to resolve", "getaddrinfo", "network is unreachable", "timed out"],
        "error.no_connection", "No connection to YouTube — check the internet connection."),
    known(&[TOO_SLOW], "error.too_slow",
        "The song took too long to load — the internet connection may be slow. Try again or pick another song."),
    for_yt_dlp(known(&["requested format is not available", "http error 403", REFUSED_MARKER], "error.refused",
        "YouTube refused this video right now. A newer yt-dlp usually fixes that within a few days — the app updates it by itself.")),
    for_yt_dlp(known(&["unable to extract", "nsig extraction failed", "signature extraction failed"], "error.cannot_read",
        "yt-dlp could not read YouTube's page.")),
    known(&["youtube-dl failed: not found"], "error.ytdlp_missing", "yt-dlp is missing — run scripts/fetch-natives."),
];

impl PlaybackError {
    pub fn explain(raw: &str) -> Self {
        let lower = raw.to_lowercase();
        let Some(k) = KNOWN.iter().find(|k| k.patterns.iter().any(|p| lower.contains(&p.to_lowercase()))) else {
            return Self {
                reason: text::get("error.generic", "The media could not be played."),
                details: raw.into(),
                song_problem: false,
                yt_dlp_may_help: false,
                youtube_paused: false,
            };
        };
        Self {
            reason: if k.key.is_empty() { k.english.into() } else { text::get(k.key, k.english) },
            details: raw.into(),
            song_problem: k.song_problem,
            yt_dlp_may_help: k.yt_dlp_may_help,
            youtube_paused: k.key == BOT,
        }
    }
}
