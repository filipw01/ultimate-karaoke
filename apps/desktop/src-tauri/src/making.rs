//! Phone orders use the Workshop's local engine. A phone can refer only to search results
//! returned by this host and jobs started through it, never a path or a Workshop session id.
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex, atomic::Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use uk_core::players::{NextSinger, Who};
use uk_core::songs::youtube_id;
use uk_songbook::QueueAdd;
use uk_songbook::making::{Job, Made, Make, Refused, Step, Video};
use uk_store::documents::Document;

use crate::creator::CreatorDocument;
use crate::desktop::{Desktop, lock};

#[derive(Default)]
pub struct Orders {
    sources: Mutex<VecDeque<(String, Source)>>,
    jobs: Mutex<VecDeque<Arc<Order>>>,
    // Session creation and removal change the same Workshop queue.
    editing: Mutex<()>,
}

struct Source {
    url: String,
    artist: String,
    title: String,
}

struct Order {
    session: String,
    client: String,
    singer: String,
    job: Mutex<Job>,
}

fn token() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!("{:016x}{:016x}", RandomState::new().hash_one(0_u8), RandomState::new().hash_one(1_u8))
}

fn failure(error: impl std::fmt::Display) -> Refused {
    log::warn!("Workshop request failed: {error}");
    Refused::Failed
}

struct Workshop(u16);

impl Workshop {
    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}/api/{path}", self.0)
    }

    fn get(&self, path: &str) -> Result<Value, Refused> {
        ureq::get(self.url(path))
            .config()
            .timeout_global(Some(Duration::from_secs(8)))
            .build()
            .call()
            .map_err(failure)?
            .body_mut()
            .read_json()
            .map_err(failure)
    }

    fn post(&self, path: &str, body: Value) -> Result<Value, Refused> {
        ureq::post(self.url(path))
            .config()
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .send_json(body)
            .map_err(failure)?
            .body_mut()
            .read_json()
            .map_err(failure)
    }

    fn remove(&self, session: &str) -> Result<bool, Refused> {
        let response = ureq::delete(self.url(&format!("processing-queue/{session}")))
            .config()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .call()
            .map_err(failure)?;
        match response.status().as_u16() {
            200 | 404 => Ok(true),
            409 => Ok(false),
            _ => Err(Refused::Failed),
        }
    }

    /// The engine lets a running step finish. Leave an existing pause alone.
    fn stop(&self, session: &str) -> Result<(), Refused> {
        if self.remove(session)? {
            return Ok(());
        }
        let paused = self.get("processing-queue")?["paused"].as_bool().ok_or(Refused::Failed)?;
        if !paused {
            self.post("processing-queue/pause", json!({}))?;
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
            self.post("processing-queue/resume", json!({}))?;
        }
        removed
    }

    fn search(&self, query: &str) -> Result<Vec<Value>, Refused> {
        if query.contains("://") {
            let video = youtube_id::try_extract(query).ok_or(Refused::Gone)?;
            let url = format!("https://www.youtube.com/watch?v={video}");
            let details = self.post("youtube/inspect", json!({"url":url}))?;
            return Ok(vec![json!({"url":url, "duration":details["duration"], "song":details})]);
        }
        let mut answer = self.post("youtube/search", json!({"query":query}))?;
        answer["results"].as_array_mut().map(std::mem::take).ok_or(Refused::Failed)
    }

    fn start(&self, source: &Source, language: &str, words: Option<String>) -> Result<String, Refused> {
        let session = self.post("new-session", json!({}))?;
        let id = session["session_id"].as_str().ok_or(Refused::Failed)?;
        self.post(&format!("processing-queue/{id}/retry"), recipe(source, language, words))?;
        Ok(id.into())
    }
}

fn recipe(source: &Source, language: &str, words: Option<String>) -> Value {
    let lyrics = match words {
        Some(text) => json!({"language":language,"source":"text","text":text}),
        None => json!({"language":language}),
    };
    json!({
        "artist":source.artist, "title":source.title, "from_step":"download",
        "settings":{"download":{"url":source.url}, "lyrics":lyrics}
    })
}

fn step(item: &Value) -> Step {
    match item["state"].as_str() {
        Some("waiting" | "downloading") => Step::Download,
        Some("separating") => Step::Split,
        Some("lyrics") => Step::Words,
        Some("generating") if item["progress"]["step"] == "write" => Step::Check,
        Some("generating") => Step::Notes,
        Some("ready") if item["autosave_error"].is_null() => Step::Check,
        _ => Step::Failed,
    }
}

impl Orders {
    fn videos(&self, results: Vec<Value>) -> Made {
        let mut known = lock(&self.sources);
        let mut videos = Vec::new();
        for row in results.iter().take(30) {
            let Some(id) = row["url"].as_str().and_then(youtube_id::try_extract) else { continue };
            let Some(title) = row["song"]["title"].as_str() else { continue };
            let artist = row["song"]["artist"].as_str().unwrap_or_default();
            let source = token();
            known.push_back((
                source.clone(),
                Source { url: format!("https://www.youtube.com/watch?v={id}"), artist: artist.into(), title: title.into() },
            ));
            videos.push(Video {
                source,
                title: format!("{artist} – {title}"),
                duration_sec: row["duration"].as_f64().unwrap_or_default() as u32,
            });
        }
        while known.len() > 256 {
            known.pop_front();
        }
        Made::Videos(videos)
    }

    pub fn request(&self, app: &AppHandle, desktop: &Desktop, request: Make) -> Result<Made, Refused> {
        match request {
            Make::Search { query } => {
                desktop.engine.start(app);
                let api = Workshop(desktop.engine.status().port.ok_or(Refused::Busy)?);
                Ok(self.videos(api.search(query.trim())?))
            }
            Make::Start { source, client, words } => {
                let _guard = self.editing.try_lock().map_err(|_| Refused::Busy)?;
                let singer = lock(&desktop.party).evening().of_phone_own(&client).ok_or(Refused::Gone)?.name.clone();
                let mut known = lock(&self.sources);
                let at = known.iter().position(|(id, _)| id == &source).ok_or(Refused::Gone)?;
                let (_, video) = known.remove(at).ok_or(Refused::Gone)?;
                drop(known);
                let api = Workshop(desktop.engine.status().port.ok_or(Refused::Busy)?);
                let folder = api.get("song-settings")?["folder"].as_str().unwrap_or_default().to_owned();
                if folder.is_empty() {
                    return Err(Refused::Failed);
                }
                let language = CreatorDocument::load(&desktop.store).language.unwrap_or_else(|| "en".into());
                let session = api.start(&video, &language, words)?;
                let job = Job { id: token(), title: video.title, step: Step::Download, remaining_sec: None };
                let order = Arc::new(Order { session, client, singer, job: Mutex::new(job.clone()) });
                let mut jobs = lock(&self.jobs);
                if jobs.len() >= 128 {
                    jobs.retain(|order| !matches!(lock(&order.job).step, Step::Queued | Step::Stopped | Step::Failed));
                }
                jobs.push_back(order.clone());
                let app = app.clone();
                std::thread::spawn(move || order.follow(&app, api, &folder));
                Ok(Made::Job(job))
            }
            Make::Status { ref id } | Make::Stop { ref id } => {
                let order = lock(&self.jobs).iter().find(|o| &lock(&o.job).id == id).cloned().ok_or(Refused::Gone)?;
                let mut job = lock(&order.job);
                if matches!(request, Make::Stop { .. }) && !matches!(job.step, Step::Queued | Step::Stopped | Step::Failed) {
                    let _guard = self.editing.try_lock().map_err(|_| Refused::Busy)?;
                    Workshop(desktop.engine.status().port.ok_or(Refused::Busy)?).stop(&order.session)?;
                    job.step = Step::Stopped;
                }
                Ok(Made::Job(job.clone()))
            }
        }
    }
}

impl Order {
    fn follow(&self, app: &AppHandle, api: Workshop, folder: &str) {
        let desktop = app.state::<Desktop>();
        let mut errors = 0;
        while !desktop.closing.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(750));
            let queue = api.get("processing-queue");
            let mut job = lock(&self.job);
            if job.step == Step::Stopped {
                return;
            }
            let Ok(queue) = queue else {
                errors += 1;
                if errors < 4 {
                    continue;
                }
                job.step = Step::Failed;
                return;
            };
            errors = 0;
            let item = queue["items"].as_array().and_then(|items| items.iter().find(|i| i["id"] == self.session));
            let Some(item) = item else {
                job.step = Step::Stopped;
                return;
            };
            job.step = step(item);
            if job.step == Step::Failed {
                return;
            }
            if item["state"] == "ready"
                && let Some(chart) = item["song_path"].as_str()
            {
                job.step = match self.publish(app, &desktop, Path::new(folder), chart) {
                    Ok(()) => Step::Queued,
                    Err(error) => {
                        log::warn!("Could not queue Workshop song: {error}");
                        Step::Failed
                    }
                };
                return;
            }
        }
    }

    fn publish(&self, app: &AppHandle, desktop: &Desktop, folder: &Path, chart: &str) -> Result<(), String> {
        let library = &desktop.library;
        let find = || library.songs().iter().find(|s| s.txt_path.as_deref() == Some(chart)).cloned();
        if find().is_none() {
            let sources = library.sources();
            let source = sources.iter().find(|s| s.path.as_deref().is_some_and(|p| Path::new(p) == folder));
            match source {
                Some(s) if s.enabled => library.rescan(&s.id, |_| {}, &desktop.closing),
                Some(_) => return Err("Workshop folder disabled".into()),
                None => library.add_local_folder(folder, |_| {}, &desktop.closing),
            }
            .map_err(|e| e.to_string())?;
        }
        let song = find().ok_or("Chart not in library")?;
        desktop.change_party(app, |party| {
            let name = party.evening().of_phone_own(&self.client).map_or_else(|| self.singer.clone(), |s| s.name.clone());
            let add = QueueAdd {
                song_id: song.id.clone(),
                client_id: self.client.clone(),
                next: false,
                singers: vec![NextSinger { who: Who::Name(name), voice: song.is_duet.then_some(0) }],
            };
            party.add_from_phone(song, &add).map_err(|e| e.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_search_result_can_supply_a_download() {
        let orders = Orders::default();
        let Made::Videos(videos) = orders.videos(vec![
            json!({"url":"file:///tmp/test", "song":{"title":"Bad"}}),
            json!({"url":"https://youtu.be/abcdefghijk","song":{"title":"One","artist":"Two"}}),
        ]) else {
            panic!()
        };
        assert_eq!(videos.len(), 1);
        assert!(!videos[0].source.contains("abcdefghijk"));
        let known = lock(&orders.sources);
        let song = &known[0].1;
        let body = recipe(song, "pl", Some("One\nTwo".into()));
        assert_eq!(body["settings"]["lyrics"], json!({"source":"text","language":"pl","text":"One\nTwo"}));
        assert_eq!(body["settings"]["download"]["url"], "https://www.youtube.com/watch?v=abcdefghijk");
        assert!(recipe(song, "pl", None)["settings"]["lyrics"]["source"].is_null());
    }

    #[test]
    fn ready_is_not_queued_until_the_file_is_published() {
        assert_eq!(step(&json!({"state":"ready"})), Step::Check);
        assert_eq!(step(&json!({"state":"ready","autosave_error":"disk"})), Step::Failed);
        assert_eq!(step(&json!({"state":"separating"})), Step::Split);
        assert_eq!(step(&json!({"state":"lyrics"})), Step::Words);
        assert_eq!(step(&json!({"state":"generating"})), Step::Notes);
    }
}
