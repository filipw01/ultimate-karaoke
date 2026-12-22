//! Phone requests only. The app resolves searches, owns Workshop jobs and queues each finished song once.
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Make {
    /// Search terms or a pasted YouTube address. Resolve only supported sources in the app.
    Search {
        query: String,
    },
    /// The app must check the opaque result id. None asks it to find the words.
    Start {
        source: String,
        client: String,
        words: Option<String>,
    },
    Status {
        id: String,
    },
    Stop {
        id: String,
    },
    /// A failed job again, with the video chosen then. `words`: instead of those that were not found.
    Retry {
        id: String,
        words: Option<String>,
    },
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    pub source: String,
    pub title: String,
    pub duration_sec: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub title: String,
    pub step: Step,
    pub remaining_sec: Option<u32>,
    /// With [`Step::Waiting`]: YouTube is asked again by itself in so many seconds.
    pub wait_sec: Option<u32>,
    /// With [`Step::Failed`].
    pub failure: Option<Failure>,
}

/// Why something could not be made. The page words the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub reason: Reason,
    /// The engine's own sentence, shown where the reason is [`Reason::Other`].
    pub said: Option<String>,
    /// The same video may work at another try.
    pub retry: bool,
}

/// The engine's codes (`services/failure_reason.py`), and the app's own: `FolderOff`, `Engine`, `Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// YouTube wants to see that nobody automatic asks, or was asked too often.
    Bot,
    Private,
    Age,
    Country,
    Live,
    Removed,
    Offline,
    NoWords,
    /// The video's title does not say who sings, so no words can be looked up.
    NoArtist,
    LyricsService,
    Tools,
    Disk,
    /// The folder for new songs is not chosen or not there.
    Folder,
    /// It is switched off in the library.
    FolderOff,
    Engine,
    Other,
}

impl Reason {
    pub const ALL: [Self; 16] = [
        Self::Bot,
        Self::Private,
        Self::Age,
        Self::Country,
        Self::Live,
        Self::Removed,
        Self::Offline,
        Self::NoWords,
        Self::NoArtist,
        Self::LyricsService,
        Self::Tools,
        Self::Disk,
        Self::Folder,
        Self::FolderOff,
        Self::Engine,
        Self::Other,
    ];

    /// Another try changes nothing: the video itself is the reason.
    pub fn is_the_videos(self) -> bool {
        matches!(self, Self::Private | Self::Age | Self::Country | Self::Live | Self::Removed | Self::NoArtist)
    }
}

impl Failure {
    pub fn new(reason: Reason, said: Option<String>) -> Self {
        Self { reason, said, retry: !reason.is_the_videos() }
    }
}

impl From<Reason> for Failure {
    fn from(reason: Reason) -> Self {
        Self::new(reason, None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// YouTube holds this computer back: this job, or one before it, waits until it is asked again.
    Waiting,
    Download,
    Split,
    Words,
    Notes,
    Check,
    Queued,
    Stopped,
    Failed,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Made {
    Videos(Vec<Video>),
    Job(Job),
}

#[derive(Debug)]
pub enum Refused {
    Later,
    Gone,
    Busy,
    Failed(Failure),
}

impl From<Failure> for Refused {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

impl Refused {
    /// `{"code": "failed", "failure": {"reason": "bot", …}}`
    pub fn body(&self) -> serde_json::Value {
        let (code, failure) = match self {
            Self::Later => ("later", None),
            Self::Gone => ("gone", None),
            Self::Busy => ("busy", None),
            Self::Failed(failure) => ("failed", Some(failure)),
        };
        serde_json::json!({ "code": code, "failure": failure })
    }
}
