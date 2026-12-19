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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Refused {
    Later,
    Gone,
    Busy,
    Failed,
}
