use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use uk_core::timing::OutputKind;

/// What a player should open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaSource {
    LocalFile(PathBuf),
    /// A YouTube video id; its streams come from the shared lookup.
    YouTube(String),
}

impl MediaSource {
    pub fn file(path: impl AsRef<Path>) -> Self {
        Self::LocalFile(path.as_ref().to_path_buf())
    }
}

impl fmt::Display for MediaSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LocalFile(path) => write!(f, "{}", path.file_name().unwrap_or_default().to_string_lossy()),
            Self::YouTube(id) => write!(f, "youtube:{id}"),
        }
    }
}

/// Which tracks to decode and where to start and stop inside the file.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadOptions {
    pub audio: bool,
    pub video: bool,
    /// Where to start inside the file (`#VIDEOGAP` when the video is the audio, or `#START`).
    pub start_sec: f64,
    /// Where to stop inside the file (`#END`), `None` = play to the end.
    pub end_sec: Option<f64>,
    /// The tallest YouTube picture to ask for. 720 is enough for projectors.
    pub max_height: u32,
    /// A second sound file that is mixed with the first, in step to the sample. When it fails the first plays alone.
    pub second_audio: Option<PathBuf>,
}

impl Default for LoadOptions {
    fn default() -> Self {
        Self { audio: true, video: true, start_sec: 0.0, end_sec: None, max_height: 720, second_audio: None }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MediaState {
    #[default]
    Idle,
    Loading,
    Buffering,
    Ready,
    Playing,
    Paused,
    Ended,
    Error,
}

/// An audio output as mpv names it. `id` is what goes into `audio-device`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputDevice {
    pub id: String,
    pub name: String,
    /// Bluetooth, a display or other, for the latency estimate of a speaker nobody measured.
    pub kind: OutputKind,
}

impl OutputDevice {
    pub fn system_default() -> Self {
        Self {
            id: uk_core::playback::output_presence::SYSTEM_DEFAULT.into(),
            name: "System default".into(),
            kind: OutputKind::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaError {
    /// The first line says what happened, the rest are mpv's or yt-dlp's own lines. For people: [`crate::PlaybackError`].
    Failed(String),
    /// Given up on request, not a failure.
    Cancelled,
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(message) => f.write_str(message),
            Self::Cancelled => f.write_str("cancelled"),
        }
    }
}

impl std::error::Error for MediaError {}

impl MediaError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self::Failed(message.into())
    }
}

/// Ends a load from another thread (the host closed the song, or loads another one). Clones are the same switch.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<Switch>);

#[derive(Debug, Default)]
struct Switch {
    cancelled: AtomicBool,
    parent: Option<Cancel>,
}

impl Cancel {
    /// A switch of its own that is also off when this one is.
    pub fn child(&self) -> Self {
        Self(Arc::new(Switch { cancelled: AtomicBool::new(false), parent: Some(self.clone()) }))
    }

    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst) || self.0.parent.as_ref().is_some_and(Self::is_cancelled)
    }

    /// Whether the other is a clone of this one.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub(crate) fn check(&self) -> Result<(), MediaError> {
        if self.is_cancelled() { Err(MediaError::Cancelled) } else { Ok(()) }
    }
}
