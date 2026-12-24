use uk_core::localization::Said;
use uk_media::{MediaPlan, MediaSource, PlaybackError};

/// Why a song does not load, or stopped, for the host.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    /// Plain sentences.
    pub reasons: Vec<Said>,
    /// What was played and what the player said, word for word, for "Show details". The app adds its version, yt-dlp's and
    /// the time.
    pub details: Option<String>,
    /// It is the song, not the connection or the drive: the library marks it.
    pub is_of_the_song: bool,
    /// Likely cured by a newer yt-dlp.
    pub yt_dlp_may_help: bool,
    /// YouTube's pause after many songs: to be explained once, not for every song.
    pub youtube_paused: bool,
}

impl Problem {
    /// The reasons in the interface's language, one line each.
    pub fn text(&self) -> String {
        self.reasons.iter().map(Said::as_str).collect::<Vec<_>>().join("\n")
    }

    /// Something that passes: a drive that is not plugged in, no connection.
    pub fn passing(reason: impl Into<Said>) -> Self {
        let reasons = vec![reason.into()];
        Self { reasons, details: None, is_of_the_song: false, yt_dlp_may_help: false, youtube_paused: false }
    }

    pub fn of_the_song(reason: impl Into<Said>) -> Self {
        Self { is_of_the_song: true, ..Self::passing(reason) }
    }

    /// The player's error in plain words. A file that does not play is the song's problem; a failure of YouTube only when
    /// the video itself is gone or blocked.
    pub(super) fn of_the_player(raw: &str, plan: Option<&MediaPlan>) -> Self {
        let error = PlaybackError::explain(raw);
        let source = plan.map(|plan| &plan.audio.source);
        let from_youtube = matches!(source, Some(MediaSource::YouTube(_)));
        // One nobody can explain, for example refused again after the retries, is typical of an outdated yt-dlp too.
        let is_unexplained = error.reason == PlaybackError::explain("").reason;
        let media = source.map_or_else(|| "?".into(), ToString::to_string);
        Self {
            reasons: vec![error.reason],
            details: Some(format!("Media: {media}\n\n{}", error.details)),
            is_of_the_song: error.song_problem || (source.is_some() && !from_youtube),
            yt_dlp_may_help: error.yt_dlp_may_help || (from_youtube && is_unexplained),
            youtube_paused: error.youtube_paused,
        }
    }
}
