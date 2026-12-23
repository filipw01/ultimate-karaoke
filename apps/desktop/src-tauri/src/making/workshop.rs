//! What the orders ask of the engine, and what its refusals mean.

use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use uk_core::songs::youtube_id;
use uk_songbook::making::{Failure, Reason, Refused, Step};

use super::Source;

const SHORT: Duration = Duration::from_secs(8);
const LONG: Duration = Duration::from_secs(30);
/// The first search installs yt-dlp, and the engine itself gives YouTube two minutes.
const YOUTUBE: Duration = Duration::from_secs(150);

/// The engine on this port.
pub struct Workshop(pub u16);

/// Which downloads the engine holds since YouTube refused one.
#[derive(Deserialize)]
pub struct HeldDownloads {
    /// Whether a refusal holds the others.
    pub hold_on_refusal: bool,
    pub held: bool,
    pub songs: Vec<Held>,
}

#[derive(Deserialize)]
pub struct Held {
    pub id: String,
    pub title: String,
    /// What the engine said when YouTube refused this one.
    pub refused: Option<String>,
}

/// The engine's code and sentence. A code this app does not know counts as none.
fn failure(answer: &Value, said: &str) -> Failure {
    let reason = serde_json::from_value(answer["reason"].clone()).unwrap_or(Reason::Other);
    Failure::new(reason, answer[said].as_str().filter(|s| !s.is_empty()).map(Into::into))
}

/// Why a song of the queue stopped; `None`: it goes on, or is there.
pub fn failure_of(item: &Value) -> Option<Failure> {
    match item["state"].as_str() {
        Some("ready") if item["autosave_error"].is_null() => None,
        Some("ready") => Some(failure(item, "autosave_error")),
        Some("waiting" | "downloading" | "separating" | "lyrics" | "generating") => None,
        _ => Some(failure(item, "error")),
    }
}

pub fn step(item: &Value) -> Step {
    match item["state"].as_str() {
        Some("separating") => Step::Split,
        Some("lyrics") => Step::Words,
        Some("generating") if item["progress"]["step"] == "write" => Step::Check,
        Some("generating") => Step::Notes,
        Some("ready") => Step::Check,
        _ => Step::Download,
    }
}

fn lyrics(language: &str, words: Option<String>) -> Value {
    match words {
        Some(text) => json!({"language":language,"source":"text","text":text}),
        None => json!({"language":language}),
    }
}

pub fn recipe(source: &Source, language: &str, words: Option<String>) -> Value {
    json!({
        "artist":source.artist, "title":source.title, "from_step":"download",
        "settings":{"download":{"url":source.url}, "lyrics":lyrics(language, words)}
    })
}

const DOWNLOADS: &str = "processing-queue/downloads";

fn read_held(answer: Value) -> Result<HeldDownloads, Failure> {
    serde_json::from_value(answer).map_err(|e| Failure::new(Reason::Other, Some(e.to_string())))
}

impl Workshop {
    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}/api/{path}", self.0)
    }

    /// `None`: 404.
    fn ask(&self, path: &str, body: Option<Value>, within: Duration) -> Result<Option<Value>, Failure> {
        let agent = ureq::Agent::new_with_defaults();
        let answer = match body {
            None => agent.get(self.url(path)).config().http_status_as_error(false).timeout_global(Some(within)).build().call(),
            Some(body) => {
                let config = agent.post(self.url(path)).config().http_status_as_error(false).timeout_global(Some(within));
                config.build().send_json(body)
            }
        };
        let mut answer = answer.map_err(|e| match e {
            // Only YouTube takes that long
            ureq::Error::Timeout(_) if within == YOUTUBE => Failure::new(Reason::Offline, Some(e.to_string())),
            e => Failure::new(Reason::Engine, Some(e.to_string())),
        })?;
        let status = answer.status().as_u16();
        let value = answer.body_mut().read_json::<Value>();
        match status {
            404 => Ok(None),
            200..300 => value.map(Some).map_err(|e| Failure::new(Reason::Other, Some(e.to_string()))),
            _ => Err(failure(&value.unwrap_or_default(), "detail")),
        }
    }

    fn get(&self, path: &str) -> Result<Value, Failure> {
        self.ask(path, None, SHORT)?.ok_or(Reason::Other.into())
    }

    fn post(&self, path: &str, body: Value, within: Duration) -> Result<Value, Failure> {
        self.ask(path, Some(body), within)?.ok_or(Reason::Other.into())
    }

    /// The songs' folder, where it is there.
    pub fn folder(&self) -> Result<PathBuf, Failure> {
        let folder = PathBuf::from(self.get("song-settings")?["folder"].as_str().unwrap_or_default());
        if folder.is_dir() { Ok(folder) } else { Err(Reason::Folder.into()) }
    }

    /// `None`: it is not in the queue any more.
    pub fn item(&self, session: &str) -> Result<Option<Value>, Failure> {
        let mut queue = self.get("processing-queue")?;
        let items = queue["items"].as_array_mut().map(std::mem::take).unwrap_or_default();
        Ok(items.into_iter().find(|item| item["id"] == session))
    }

    pub fn held(&self) -> Result<HeldDownloads, Failure> {
        read_held(self.get(DOWNLOADS)?)
    }

    fn tell_held(&self, body: Value) -> Result<HeldDownloads, Failure> {
        read_held(self.post(DOWNLOADS, body, SHORT)?)
    }

    /// From now on a refusal holds the other downloads. With `refused`, these were refused already.
    pub fn hold(&self, refused: Option<Vec<String>>) -> Result<HeldDownloads, Failure> {
        self.tell_held(match refused {
            Some(sessions) => json!({"hold_on_refusal":true, "hold":sessions}),
            None => json!({"hold_on_refusal":true}),
        })
    }

    pub fn allow(&self, session: &str) -> Result<(), Failure> {
        self.tell_held(json!({"allow":session})).map(drop)
    }

    pub fn forget(&self, session: &str) -> Result<(), Failure> {
        self.tell_held(json!({"forget":session})).map(drop)
    }

    pub fn fail_held(&self, said: &str) -> Result<(), Failure> {
        self.tell_held(json!({"fail":said})).map(drop)
    }

    pub fn release(&self) -> Result<(), Failure> {
        self.tell_held(json!({"release":true})).map(drop)
    }

    pub fn search(&self, query: &str) -> Result<Vec<Value>, Refused> {
        if query.contains("://") {
            let video = youtube_id::try_extract(query).ok_or(Refused::Gone)?;
            let url = format!("https://www.youtube.com/watch?v={video}");
            let details = self.post("youtube/inspect", json!({"url":url}), YOUTUBE)?;
            return Ok(vec![json!({"url":url, "duration":details["duration"], "song":details})]);
        }
        let mut answer = self.post("youtube/search", json!({"query":query}), YOUTUBE)?;
        Ok(answer["results"].as_array_mut().map(std::mem::take).unwrap_or_default())
    }

    pub fn start(&self, source: &Source, language: &str, words: Option<String>) -> Result<String, Failure> {
        let session = self.post("new-session", json!({}), LONG)?;
        let id = session["session_id"].as_str().ok_or(Reason::Other)?;
        self.post(&format!("processing-queue/{id}/retry"), recipe(source, language, words), LONG)?;
        Ok(id.into())
    }

    /// A song that failed goes on at the step it failed at. `replaces`: also over a chart
    /// that is done, which somebody has said yes to before. `false`: the engine has it no more.
    pub fn again(&self, session: &str, language: &str, words: Option<String>, replaces: bool) -> Result<bool, Failure> {
        let item = self.item(session)?;
        match item.as_ref().and_then(|item| item["state"].as_str()) {
            Some("ready") => {
                let output = format!("song-output/{session}");
                let mut answer = self.ask(&output, Some(json!({})), LONG)?;
                while answer.as_ref().is_some_and(|it| it["saving"] == true) {
                    std::thread::sleep(Duration::from_millis(200));
                    answer = self.ask(&output, None, SHORT)?;
                }
                Ok(answer.is_some())
            }
            // Somebody was faster, in the Workshop
            Some("waiting" | "downloading" | "separating" | "lyrics" | "generating") => Ok(true),
            _ => {
                let settings = words.map(|words| json!({"lyrics": lyrics(language, Some(words))})).unwrap_or(json!({}));
                let path = format!("processing-queue/{session}/retry");
                Ok(self.ask(&path, Some(json!({"settings":settings, "replace_done":replaces})), LONG)?.is_some())
            }
        }
    }

    fn remove(&self, session: &str) -> Result<bool, Refused> {
        let response = ureq::delete(self.url(&format!("processing-queue/{session}")))
            .config()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .call()
            .map_err(|e| Failure::new(Reason::Engine, Some(e.to_string())))?;
        match response.status().as_u16() {
            200 | 404 => Ok(true),
            409 => Ok(false),
            status => Err(Failure::new(Reason::Other, Some(format!("HTTP {status}"))).into()),
        }
    }

    /// The engine lets a running step finish. Leave an existing pause alone.
    pub fn stop(&self, session: &str) -> Result<(), Refused> {
        if self.remove(session)? {
            return Ok(());
        }
        let paused = self.get("processing-queue")?["paused"].as_bool().unwrap_or_default();
        if !paused {
            self.post("processing-queue/pause", json!({}), LONG)?;
        }
        let removed = (|| {
            for _ in 0..100 {
                if self.remove(session)? {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(Refused::Busy)
        })();
        if !paused {
            self.post("processing-queue/resume", json!({}), LONG)?;
        }
        removed
    }
}
