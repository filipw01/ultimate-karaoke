//! What plays for a song: the six media cases of Ultrastar DJ (`docs/02-media-engine.md`). Pure.

use std::path::PathBuf;

use uk_core::localization::text;
use uk_core::songs::Song;

use crate::types::{LoadOptions, MediaError, MediaSource};

/// The media of a song. [`SongMedia::of`] fills it from a [`Song`]; the app may change it before [`resolve`], for
/// example to sing with the vocal stem mixed in.
#[derive(Debug, Clone, PartialEq)]
pub struct SongMedia {
    pub audio_path: Option<PathBuf>,
    /// Optional instrumental stem mixed with the vocal stem (`audio_path` is then the vocals).
    pub instrumental_path: Option<PathBuf>,
    pub vocals_gain: f64,
    pub instrumental_gain: f64,
    pub video_path: Option<PathBuf>,
    pub youtube_id: Option<String>,
    pub background_path: Option<PathBuf>,
    pub cover_path: Option<PathBuf>,
    /// `#VIDEOGAP`: where in the video the song content begins.
    pub video_gap_sec: f64,
    /// `#START`, seconds into the audio.
    pub start_sec: Option<f64>,
    /// `#END`, seconds into the audio.
    pub end_sec: Option<f64>,
}

impl Default for SongMedia {
    fn default() -> Self {
        Self {
            audio_path: None,
            instrumental_path: None,
            vocals_gain: 1.0,
            instrumental_gain: 1.0,
            video_path: None,
            youtube_id: None,
            background_path: None,
            cover_path: None,
            video_gap_sec: 0.0,
            start_sec: None,
            end_sec: None,
        }
    }
}

impl SongMedia {
    /// The song's `#MP3` with its video, YouTube id, pictures and times. The stems are the app's choice.
    pub fn of(song: &Song) -> Self {
        let path = |p: &Option<String>| p.as_deref().filter(|p| !p.is_empty()).map(PathBuf::from);
        Self {
            audio_path: path(&song.audio_path),
            video_path: path(&song.video_path),
            youtube_id: song.youtube_id.clone().filter(|id| !id.is_empty()),
            background_path: path(&song.background_path),
            cover_path: path(&song.cover_path),
            video_gap_sec: song.video_gap_sec.unwrap_or(0.0),
            start_sec: song.start_sec,
            end_sec: song.end_ms.map(|ms| ms / 1000.0),
            ..Self::default()
        }
    }
}

/// How `#VIDEOGAP` applies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VideoGapMode {
    /// No video, so no gap.
    #[default]
    None,
    /// Separate audio file: the picture must be at `game time + gap`.
    OffsetVisual,
    /// The video is the audio: both start at the gap, and game time = position − gap.
    SkipIntro,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StaticBackground {
    #[default]
    None,
    Image,
    Cover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioTrack {
    Vocals,
    Instrumental,
}

/// One player's job inside a plan.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaRole {
    pub source: MediaSource,
    pub options: LoadOptions,
}

/// What each player of a channel plays for a song.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaPlan {
    /// The authority for time. May also carry the picture (cases 4 and 6).
    pub audio: MediaRole,
    /// Second audio file in step with the first, when the vocals and the instrumental are separate files.
    pub secondary_audio: Option<MediaRole>,
    pub vocals_gain: f64,
    pub instrumental_gain: f64,
    /// Separate silent player for the picture (cases 2 and 3).
    pub visual: Option<MediaRole>,
    pub gap_mode: VideoGapMode,
    pub video_gap_sec: f64,
    pub background: StaticBackground,
    pub background_path: Option<PathBuf>,
    /// Which of the six documented cases this is, for logs and tests.
    pub case: u8,
}

impl MediaPlan {
    pub fn audio_role_has_video(&self) -> bool {
        self.audio.options.video
    }

    /// Game time 0 is this position inside the audio player's file.
    pub fn audio_origin_sec(&self) -> f64 {
        if self.gap_mode == VideoGapMode::SkipIntro { self.video_gap_sec } else { 0.0 }
    }
}

/// Maps a song's media onto players.
pub fn resolve(song: &SongMedia, max_height: u32) -> Result<MediaPlan, MediaError> {
    let gap = song.video_gap_sec.max(0.0);
    let start = song.start_sec.unwrap_or(0.0);
    let video = song.video_path.as_ref().map(MediaSource::file);
    let youtube = song.youtube_id.clone().map(MediaSource::YouTube);

    if let Some(audio_path) = &song.audio_path {
        let options = LoadOptions { video: false, start_sec: start, end_sec: song.end_sec, ..Default::default() };
        let secondary_audio =
            song.instrumental_path.as_ref().map(|path| MediaRole { source: MediaSource::file(path), options: options.clone() });
        let mix = secondary_audio.is_some();
        let mut plan = MediaPlan {
            audio: MediaRole { source: MediaSource::file(audio_path), options },
            secondary_audio,
            vocals_gain: if mix { song.vocals_gain.clamp(0.0, 1.0) } else { 1.0 },
            instrumental_gain: if mix { song.instrumental_gain.clamp(0.0, 1.0) } else { 1.0 },
            visual: None,
            gap_mode: VideoGapMode::None,
            video_gap_sec: 0.0,
            background: StaticBackground::None,
            background_path: None,
            case: 0,
        };
        // A local video beats YouTube as the picture.
        if let Some((case, source)) = video.map(|v| (2, v)).or(youtube.map(|y| (3, y))) {
            let options = LoadOptions { audio: false, max_height, start_sec: start + gap, ..Default::default() };
            plan.visual = Some(MediaRole { source, options });
            plan.gap_mode = VideoGapMode::OffsetVisual;
            plan.video_gap_sec = gap;
            plan.case = case;
        } else if let Some(background) = &song.background_path {
            plan.background = StaticBackground::Image;
            plan.background_path = Some(background.clone());
            plan.case = 1;
        } else {
            plan.background = if song.cover_path.is_some() { StaticBackground::Cover } else { StaticBackground::None };
            plan.background_path = song.cover_path.clone();
            plan.case = 5;
        }
        return Ok(plan);
    }

    // The video is the audio. Skip the intro for both.
    let (case, source) = youtube.map(|y| (4, y)).or(video.map(|v| (6, v))).ok_or_else(|| {
        MediaError::new(text::get("media.nothing_to_play", "Song has no playable media (no #MP3, #VIDEO or YouTube id)."))
    })?;
    Ok(MediaPlan {
        audio: MediaRole {
            source,
            options: LoadOptions {
                max_height,
                start_sec: start + gap,
                end_sec: song.end_sec.map(|end| end + gap),
                ..Default::default()
            },
        },
        secondary_audio: None,
        vocals_gain: 1.0,
        instrumental_gain: 1.0,
        visual: None,
        gap_mode: VideoGapMode::SkipIntro,
        video_gap_sec: gap,
        background: StaticBackground::None,
        background_path: None,
        case,
    })
}
