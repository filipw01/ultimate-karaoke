use serde::{Deserialize, Serialize};

use super::Song;
use crate::casing::starts_with_ignore_case;
use crate::localization::Said;

/// The file system as the song checks see it.
pub trait FileExistence {
    fn exists(&self, path: &str) -> bool;
    /// Reads a text file, or `None` if unreadable.
    fn read_text(&self, path: &str) -> Option<String>;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongValidationError {
    pub field: String,
    pub message: Said,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongValidation {
    pub errors: Vec<SongValidationError>,
    /// The patched copy — always load this one, not the original.
    pub song: Song,
}

impl SongValidation {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Runs before preview / queue / load. Missing optional files are taken out of the returned copy so the media
/// resolver's fallback chain applies; only a song with nothing left to play is rejected.
pub fn validate(song: &Song, files: &impl FileExistence) -> SongValidation {
    let mut errors = Vec::new();
    let mut error = |field: &str, message: Said| errors.push(SongValidationError { field: field.to_owned(), message });
    let mut patched = song.clone();

    if song.title.trim().is_empty() {
        error("title", Said::get("check.no_title", "Missing required tag: #TITLE"));
    }

    if song.artist.trim().is_empty() {
        error("artist", Said::get("check.no_artist", "Missing required tag: #ARTIST"));
    }

    if song.bpm <= 0.0 || !song.bpm.is_finite() {
        error("bpm", Said::get("check.no_bpm", "Missing or invalid #BPM — notes cannot be timed"));
    }

    if song.txt_path.as_deref().and_then(|txt| files.read_text(txt)).is_some_and(|text| !has_note_line(&text)) {
        error("notes", Said::get("check.no_notes", "Song has no singable notes"));
    }

    let missing = |path: &Option<String>| path.clone().filter(|p| !is_remote(p) && !files.exists(p));

    if let Some(audio) = missing(&song.audio_path) {
        if song.has_vocal_stem() || song.has_instrumental() || song.has_local_video() || song.has_youtube() {
            patched.audio_path = None;
        } else {
            error("audioPath", Said::format("check.audio_missing", "Audio file not found: {0}", &[audio.into()]));
        }
    }

    if missing(&song.vocals_path).is_some() {
        patched.vocals_path = None;
    }

    if missing(&song.instrumental_path).is_some() {
        patched.instrumental_path = None;
    }

    if let Some(video) = missing(&song.video_path) {
        if !song.has_local_audio() && !song.has_youtube() {
            error(
                "videoPath",
                Said::format("check.video_missing", "Video file not found (sole audio source): {0}", &[video.into()]),
            );
        } else {
            patched.video_path = None;
        }
    }

    // Pictures are always files: an address counts as missing.
    for picture in [&mut patched.cover_path, &mut patched.background_path] {
        if picture.as_deref().is_some_and(|p| !files.exists(p)) {
            *picture = None;
        }
    }

    if !patched.has_local_audio() && !patched.has_instrumental() && !patched.has_local_video() && !patched.has_youtube() {
        error("audio", Said::get("check.no_audio", "No playable audio source — all files are missing"));
    }

    SongValidation { errors, song: patched }
}

fn has_note_line(text: &str) -> bool {
    text.split('\n').any(|line| {
        let mut chars = line.trim_start().chars();
        matches!(
            (chars.next(), chars.next()),
            (Some(':' | '*' | 'F' | 'R' | 'G'), Some(' ')) | (Some('F' | 'R' | 'G'), Some(':'))
        )
    })
}

fn is_remote(path: &str) -> bool {
    starts_with_ignore_case(path, "http://") || starts_with_ignore_case(path, "https://")
}
