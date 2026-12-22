//! Phone orders use the Workshop's local engine. A phone can refer only to search results
//! returned by this host and jobs started through it, never a path or a Workshop session id.
//!
//! Orders stand in one line until their video is there, and only the first of them is with the engine. YouTube may take
//! this computer for a robot: then the whole line waits, and its first order asks again after 5, 15 and 30 minutes.

mod host;
#[cfg(test)]
mod tests;
mod workshop;

use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;
use uk_core::songs::youtube_id;
use uk_songbook::making::{Failure, Job, Made, Make, Reason, Refused, Step, Video};

pub use host::Tv;
use workshop::{Workshop, failure_of, step};

use crate::desktop::lock;

/// What the orders need of the app.
pub trait Host: Send + Sync + 'static {
    /// `None`: the engine does not run.
    fn port(&self) -> Option<u16>;
    /// Also when it runs already. The error is for the log and the phone.
    fn start_engine(&self) -> Result<u16, String>;
    fn language(&self) -> String;
    /// The name of the singer with this phone.
    fn singer(&self, client: &str) -> Option<String>;
    /// Whether songs from this folder get into the library.
    fn check_folder(&self, folder: &Path) -> Result<(), Failure>;
    /// The finished chart goes into the library, and its song into the queue for this singer.
    fn publish(&self, folder: &Path, chart: &str, client: &str, singer: &str) -> Result<(), Failure>;
    fn is_closing(&self) -> bool;
}

pub struct Pace {
    /// How often the engine is asked how far it is.
    pub poll: Duration,
    /// After each refusal of YouTube, until it is asked again. After the last one the orders fail.
    pub waits: Vec<Duration>,
}

impl Pace {
    /// `--check-youtube-waits 6,6`: seconds, for a check that cannot wait an hour.
    pub fn of_options() -> Self {
        let waits = crate::option("--check-youtube-waits").and_then(|waits| {
            let seconds = waits.to_str()?.split(',').map(|s| s.parse().ok().map(Duration::from_secs));
            seconds.collect::<Option<Vec<_>>>()
        });
        waits.map(|waits| Self { waits, ..Self::default() }).unwrap_or_default()
    }
}

impl Default for Pace {
    fn default() -> Self {
        Self { poll: Duration::from_millis(750), waits: [5, 15, 30].map(|minutes| Duration::from_secs(minutes * 60)).into() }
    }
}

pub struct Orders {
    host: Box<dyn Host>,
    pace: Pace,
    sources: Mutex<VecDeque<(String, Source)>>,
    jobs: Mutex<VecDeque<Arc<Order>>>,
    line: Mutex<Line>,
    // Session creation and removal change the same Workshop queue.
    editing: Mutex<()>,
}

/// The orders whose video is not there yet. Only the first one may ask YouTube.
#[derive(Default)]
struct Line {
    orders: VecDeque<Arc<Order>>,
    /// How often in a row YouTube refused.
    refused: usize,
    /// Nobody asks before.
    until: Option<Instant>,
}

struct Source {
    url: String,
    artist: String,
    title: String,
}

struct Order {
    client: String,
    singer: String,
    language: String,
    source: Source,
    words: Mutex<Option<String>>,
    /// The Workshop's, once the engine has it.
    session: Mutex<Option<String>>,
    has_video: AtomicBool,
    job: Mutex<Job>,
}

fn token() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!("{:016x}{:016x}", RandomState::new().hash_one(0_u8), RandomState::new().hash_one(1_u8))
}

fn is_over(step: Step) -> bool {
    matches!(step, Step::Queued | Step::Stopped | Step::Failed)
}

fn log_failure(what: &str, failure: &Failure) {
    log::warn!("{what} failed, {:?}: {}", failure.reason, failure.said.as_deref().unwrap_or("-"));
}

impl Orders {
    pub fn new(host: impl Host, pace: Pace) -> Arc<Self> {
        Arc::new(Self {
            host: Box::new(host),
            pace,
            sources: Mutex::default(),
            jobs: Mutex::default(),
            line: Mutex::default(),
            editing: Mutex::default(),
        })
    }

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

    /// Blocks: a search takes seconds, the first one minutes.
    pub fn request(self: &Arc<Self>, request: Make) -> Result<Made, Refused> {
        match request {
            Make::Search { query } => {
                let results = self.engine().map_err(Refused::from).and_then(|api| api.search(query.trim()));
                if let Err(Refused::Failed(failure)) = &results {
                    log_failure("A phone's search for a video", failure);
                }
                Ok(self.videos(results?))
            }
            Make::Start { source, client, words } => {
                let singer = self.host.singer(&client).ok_or(Refused::Gone)?;
                if let Some(port) = self.host.port()
                    && let Err(failure) = self.folder(&Workshop(port))
                {
                    log_failure("A phone's order", &failure);
                    return Err(failure.into());
                }
                let mut known = lock(&self.sources);
                let at = known.iter().position(|(id, _)| id == &source).ok_or(Refused::Gone)?;
                let (_, source) = known.remove(at).ok_or(Refused::Gone)?;
                drop(known);
                let title = source.title.clone();
                let job = Job { id: token(), title, step: Step::Download, remaining_sec: None, wait_sec: None, failure: None };
                let order = Arc::new(Order {
                    client,
                    singer,
                    language: self.host.language(),
                    source,
                    words: Mutex::new(words),
                    session: Mutex::default(),
                    has_video: AtomicBool::default(),
                    job: Mutex::new(job),
                });
                let mut jobs = lock(&self.jobs);
                if jobs.len() >= 128 {
                    jobs.retain(|order| !is_over(order.step()));
                }
                jobs.push_back(order.clone());
                drop(jobs);
                Ok(self.begin(order))
            }
            Make::Status { id } => Ok(Made::Job(self.view(&*self.order(&id)?))),
            Make::Stop { id } => {
                let order = self.order(&id)?;
                if !is_over(order.step()) {
                    // Not while the engine is just given it
                    let _guard = self.editing.try_lock().map_err(|_| Refused::Busy)?;
                    let session = lock(&order.session).clone();
                    if let (Some(session), Some(port)) = (session, self.host.port()) {
                        Workshop(port).stop(&session)?;
                    }
                    order.reach(Step::Stopped);
                    self.leave(&order);
                }
                Ok(Made::Job(self.view(&order)))
            }
            Make::Retry { id, words } => {
                let order = self.order(&id)?;
                let mut job = lock(&order.job);
                if !job.failure.as_ref().is_some_and(|failure| failure.retry) {
                    drop(job);
                    return Ok(Made::Job(self.view(&order)));
                }
                if words.is_some() {
                    *lock(&order.words) = words;
                }
                (job.step, job.failure) = (Step::Download, None);
                drop(job);
                Ok(self.begin(order))
            }
        }
    }

    fn order(&self, id: &str) -> Result<Arc<Order>, Refused> {
        lock(&self.jobs).iter().find(|order| lock(&order.job).id == id).cloned().ok_or(Refused::Gone)
    }

    /// As the phone sees it.
    fn view(&self, order: &Order) -> Job {
        let mut job = lock(&order.job).clone();
        let line = lock(&self.line);
        if let Some(until) = line.until.filter(|_| !is_over(job.step) && line.orders.iter().any(|it| std::ptr::eq(&**it, order)))
        {
            job.step = Step::Waiting;
            job.wait_sec = Some(until.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u32);
        }
        job
    }

    fn engine(&self) -> Result<Workshop, Failure> {
        self.host.start_engine().map(Workshop).map_err(|said| Failure::new(Reason::Engine, Some(said)))
    }

    fn folder(&self, api: &Workshop) -> Result<std::path::PathBuf, Failure> {
        let folder = api.folder()?;
        self.host.check_folder(&folder)?;
        Ok(folder)
    }

    fn begin(self: &Arc<Self>, order: Arc<Order>) -> Made {
        if !order.has_video() {
            let mut line = lock(&self.line);
            if line.orders.is_empty() && line.until.is_none_or(|until| until <= Instant::now()) {
                (line.refused, line.until) = (0, None);
            }
            line.orders.push_back(order.clone());
        }
        let job = self.view(&order);
        let orders = self.clone();
        std::thread::spawn(move || orders.run(&order));
        Made::Job(job)
    }

    /// Until the song is in the queue, or never will be.
    fn run(&self, order: &Arc<Order>) {
        while order.has_video() || self.is_its_turn(order) {
            let failure = match self.make(order) {
                Ok(()) => break,
                Err(failure) => failure,
            };
            if failure.reason != Reason::Bot || order.has_video() {
                // Out of the line first: "Try again" may bring it back at once
                self.leave(order);
                return order.fail(failure);
            }
            if !self.wait_for_youtube(order, failure) {
                return;
            }
        }
        self.leave(order);
    }

    /// Waits. `false`: it was stopped, or the app closes.
    fn is_its_turn(&self, order: &Arc<Order>) -> bool {
        loop {
            if self.host.is_closing() || is_over(order.step()) {
                return false;
            }
            let mut line = lock(&self.line);
            let is_first = line.orders.front().is_some_and(|first| Arc::ptr_eq(first, order));
            if is_first && line.until.is_none_or(|until| until <= Instant::now()) {
                line.until = None;
                return true;
            }
            drop(line);
            std::thread::sleep(self.pace.poll);
        }
    }

    /// YouTube refused the first of the line. `false`: once too often, and all of them have failed.
    fn wait_for_youtube(&self, order: &Order, failure: Failure) -> bool {
        let mut line = lock(&self.line);
        line.refused += 1;
        let (tried, session) = (line.refused, order.session());
        if let Some(wait) = self.pace.waits.get(tried - 1) {
            log::warn!("YouTube refused session {session}, {tried} times now; asked again in {} s", wait.as_secs());
            line.until = Some(Instant::now() + *wait);
            return true;
        }
        let all = std::mem::take(&mut *line).orders;
        drop(line);
        all.iter().for_each(|order| order.fail(failure.clone()));
        false
    }

    /// The next one's turn.
    fn leave(&self, order: &Arc<Order>) {
        lock(&self.line).orders.retain(|it| !Arc::ptr_eq(it, order));
    }

    /// `Ok`: in the queue, or stopped.
    fn make(&self, order: &Arc<Order>) -> Result<(), Failure> {
        let folder = {
            let _guard = lock(&self.editing);
            if is_over(order.step()) {
                return Ok(());
            }
            let api = self.engine()?;
            let folder = self.folder(&api)?;
            let words = lock(&order.words).clone();
            let mut session = lock(&order.session);
            let goes_on = match &*session {
                Some(session) => api.again(session, &order.language, words.clone())?,
                None => false,
            };
            if !goes_on {
                *session = None;
                *session = Some(api.start(&order.source, &order.language, words)?);
            }
            folder
        };
        self.follow(order, &folder)
    }

    fn follow(&self, order: &Arc<Order>, folder: &Path) -> Result<(), Failure> {
        let session = order.session();
        let mut errors = 0;
        while !self.host.is_closing() {
            std::thread::sleep(self.pace.poll);
            if is_over(order.step()) {
                return Ok(());
            }
            let stopped = || Failure::new(Reason::Engine, None);
            let item = match self.host.port().ok_or_else(stopped).and_then(|port| Workshop(port).item(&session)) {
                Ok(item) => item,
                Err(_) if errors < 3 => {
                    errors += 1;
                    continue;
                }
                Err(failure) => return Err(Failure::new(Reason::Engine, failure.said)),
            };
            errors = 0;
            // Taken out in the Workshop
            let Some(item) = item else {
                order.reach(Step::Stopped);
                return Ok(());
            };
            if let Some(failure) = failure_of(&item) {
                return Err(failure);
            }
            let step = step(&item);
            if step != Step::Download && !order.has_video.swap(true, Ordering::Relaxed) {
                self.leave(order);
                lock(&self.line).refused = 0;
            }
            if let Some(chart) = item["song_path"].as_str().filter(|_| item["state"] == "ready") {
                // Not stopped in the middle of it
                let mut job = lock(&order.job);
                if !is_over(job.step) {
                    self.host.publish(folder, chart, &order.client, &order.singer)?;
                    job.step = Step::Queued;
                }
                return Ok(());
            }
            order.reach(step);
        }
        Ok(())
    }
}

impl Order {
    fn step(&self) -> Step {
        lock(&self.job).step
    }

    fn has_video(&self) -> bool {
        self.has_video.load(Ordering::Relaxed)
    }

    /// For the log and the engine.
    fn session(&self) -> String {
        lock(&self.session).clone().unwrap_or_else(|| "none yet".into())
    }

    /// What is over stays over.
    fn reach(&self, step: Step) {
        let mut job = lock(&self.job);
        if !is_over(job.step) {
            job.step = step;
        }
    }

    fn fail(&self, failure: Failure) {
        log_failure(&format!("A phone's order, session {},", self.session()), &failure);
        let mut job = lock(&self.job);
        if !is_over(job.step) {
            (job.step, job.failure) = (Step::Failed, Some(failure));
        }
    }
}
