//! Phone orders use the Workshop's local engine. A phone can refer only to search results
//! returned by this host and jobs started through it, never a path or a Workshop session id.
//!
//! Orders stand in one line until their video is there, and only the first of them is with the engine. YouTube may take
//! this computer for a robot: then the whole line waits, and its first order asks again after 5, 15 and 30 minutes.
//! It refuses the computer, not the phone: songs downloaded in the Workshop join the same line once it has refused one of
//! them or an order. The engine holds their downloads meanwhile, and only this line allows one.

pub mod host;
#[cfg(test)]
mod tests;
mod workshop;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use uk_core::players::NextSinger;
use uk_core::songs::youtube_id;
use uk_songbook::making::{Failure, Job, Made, Make, Reason, Refused, Step, Video};
use uk_songbook::{PhoneNamed, QueueRefused};

pub use host::Tv;
use workshop::{Held, Workshop, failure_of, step};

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
    /// Who will sing this order's song, until it is in the queue. Empty: everybody.
    fn name_singers(&self, order: &str, client: &str, singers: &[NextSinger]) -> Result<(), QueueRefused>;
    fn singers(&self, order: &str) -> Vec<NextSinger>;
    fn forget_singers(&self, order: &str);
    /// Whether songs from this folder get into the library.
    fn check_folder(&self, folder: &Path) -> Result<(), Failure>;
    /// The finished chart goes into the library, and its song into the queue for the order's singers, or with
    /// none of them left for the phone that ordered it.
    fn publish(&self, folder: &Path, chart: &str, order: &str, client: &str, singer: &str) -> Result<(), Failure>;
    fn line_changed(&self, line: YoutubeLine);
    fn is_closing(&self) -> bool;
}

/// The songs whose video is not there yet, as the TV shows them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct YoutubeLine {
    /// Until YouTube is asked again; `None`: nobody waits for that.
    pub wait_sec: Option<u32>,
    /// The Workshop's sessions in the line, the first one first. The engine may still call the one that was refused failed.
    pub sessions: Vec<String>,
    /// The titles of those in the line that have no session yet.
    pub songs: Vec<String>,
    /// The songs phones ordered that are being made, in the line or past it. The Workshop's own are not here.
    pub orders: Vec<Ordered>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Ordered {
    /// The Workshop's.
    pub session: String,
    /// The singer with the phone.
    pub by: Option<String>,
    /// As the phone shows it; `None`: not known.
    pub remaining_sec: Option<u32>,
}

impl YoutubeLine {
    /// Whether the TV has to hear of it. The seconds pass by themselves.
    fn is_news(&self, told: &Self) -> bool {
        let is_new = |now: Option<u32>, before: Option<u32>| now.is_some() != before.is_some() || now > before;
        let same_order = |(now, before): (&Ordered, &Ordered)| {
            (&now.session, &now.by) == (&before.session, &before.by) && !is_new(now.remaining_sec, before.remaining_sec)
        };
        is_new(self.wait_sec, told.wait_sec)
            || (&self.sessions, &self.songs) != (&told.sessions, &told.songs)
            || self.orders.len() != told.orders.len()
            || !self.orders.iter().zip(&told.orders).all(same_order)
    }
}

pub struct Pace {
    /// How often the engine is asked how far it is.
    pub poll: Duration,
    /// After each refusal of YouTube, until it is asked again. After the last one the orders fail.
    pub waits: Vec<Duration>,
    /// So long nobody can ask at once a second time.
    pub ask_now: Duration,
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
        Self {
            poll: Duration::from_millis(750),
            waits: [5, 15, 30].map(|minutes| Duration::from_secs(minutes * 60)).into(),
            ask_now: Duration::from_secs(60),
        }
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
    // While the engine is given a song, or its held downloads are compared with the line.
    holding: Mutex<()>,
}

/// The orders whose video is not there yet. Only the first one may ask YouTube.
#[derive(Default)]
struct Line {
    orders: VecDeque<Arc<Order>>,
    /// How often in a row YouTube refused.
    refused: usize,
    /// Nobody asks before.
    until: Option<Instant>,
    /// Somebody asked at once: where `until` was.
    planned: Option<Instant>,
    asked_now: Option<Instant>,
}

impl Line {
    /// YouTube gave a video.
    fn is_open(&mut self) {
        (self.refused, self.planned) = (0, None);
    }

    fn waits(&self) -> bool {
        self.until.is_some_and(|until| until > Instant::now())
    }

    fn wait_sec(&self) -> Option<u32> {
        self.until.map(|until| until.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u32)
    }

    fn has(&self, session: &str) -> bool {
        self.orders.iter().any(|order| lock(&order.session).as_deref() == Some(session))
    }
}

struct Source {
    url: String,
    artist: String,
    title: String,
}

struct Guest {
    client: String,
    singer: String,
}

struct Order {
    /// Whose song it will be; `None`: downloaded in the Workshop, which has its session already and makes the rest.
    guest: Option<Guest>,
    language: String,
    source: Source,
    words: Mutex<Option<String>>,
    /// The Workshop's, once the engine has it.
    session: Mutex<Option<String>>,
    has_video: AtomicBool,
    /// While its song is put into the library, which may take long: nobody who only wants to know waits for that.
    publishing: Mutex<()>,
    job: Mutex<Job>,
}

fn token() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!("{:016x}{:016x}", RandomState::new().hash_one(0_u8), RandomState::new().hash_one(1_u8))
}

fn new_job(id: String, title: String) -> Job {
    Job { id, title, step: Step::Download, remaining_sec: None, wait_sec: None, failure: None, singers: Vec::new() }
}

fn next_singers(sent: Vec<PhoneNamed>) -> Vec<NextSinger> {
    sent.into_iter().filter_map(PhoneNamed::singer).collect()
}

fn is_over(step: Step) -> bool {
    matches!(step, Step::Queued | Step::Stopped | Step::Failed)
}

fn log_failure(what: &str, failure: &Failure) {
    log::warn!("{what} failed, {:?}: {}", failure.reason, failure.said.as_deref().unwrap_or("-"));
}

impl Orders {
    pub fn new(host: impl Host, pace: Pace) -> Arc<Self> {
        let orders = Arc::new(Self {
            host: Box::new(host),
            pace,
            sources: Mutex::default(),
            jobs: Mutex::default(),
            line: Mutex::default(),
            editing: Mutex::default(),
            holding: Mutex::default(),
        });
        let (watched, poll) = (Arc::downgrade(&orders), orders.pace.poll);
        std::thread::spawn(move || {
            let mut told = YoutubeLine::default();
            loop {
                std::thread::sleep(poll);
                let Some(orders) = watched.upgrade().filter(|orders| !orders.host.is_closing()) else { return };
                if let Err(failure) = orders.look_after_the_workshop() {
                    log::debug!("The held downloads are not known: {failure:?}");
                }
                let line = orders.youtube_line();
                if line.is_news(&told) {
                    orders.host.line_changed(line.clone());
                }
                told = line;
            }
        });
        orders
    }

    pub fn youtube_line(&self) -> YoutubeLine {
        let jobs: Vec<_> = lock(&self.jobs).iter().filter(|order| !is_over(order.step())).cloned().collect();
        let ordered = jobs.iter().filter_map(|order| {
            let (guest, session) = (order.guest.as_ref()?, lock(&order.session).clone()?);
            let by = self.host.singer(&guest.client).or_else(|| Some(guest.singer.clone()));
            Some(Ordered { session, by, remaining_sec: lock(&order.job).remaining_sec })
        });
        let orders = ordered.collect();
        let line = lock(&self.line);
        let mut known = YoutubeLine { wait_sec: line.wait_sec(), orders, ..YoutubeLine::default() };
        for order in line.orders.iter().filter(|order| !is_over(order.step())) {
            match &*lock(&order.session) {
                Some(session) => known.sessions.push(session.clone()),
                None => known.songs.push(order.source.title.clone()),
            }
        }
        known
    }

    /// The first of the line asks YouTube at once instead of waiting. Not twice within a minute.
    pub fn ask_now(&self) {
        let mut line = lock(&self.line);
        let now = Instant::now();
        if !line.waits() || line.orders.is_empty() || line.asked_now.is_some_and(|at| now - at < self.pace.ask_now) {
            return;
        }
        log::info!("YouTube is asked at once");
        (line.planned, line.until, line.asked_now) = (line.until, Some(now), Some(now));
    }

    /// The engine holds downloads once YouTube refused one. Those of the Workshop join the line; its first one is allowed to
    /// ask when it is time, and with nobody left all may go on.
    fn look_after_the_workshop(self: &Arc<Self>) -> Result<(), Failure> {
        let Some(port) = self.host.port() else { return Ok(()) };
        let api = Workshop(port);
        let holding = lock(&self.holding);
        let mut held = api.held()?;
        let waits = lock(&self.line).waits();
        if !held.hold_on_refusal || (waits && !held.held) {
            // An engine that is new, or began again while the line waits
            held = api.hold(waits.then(|| self.youtube_line().sessions))?;
        }
        if !held.held {
            return Ok(());
        }
        for song in &held.songs {
            if lock(&self.line).has(&song.id) {
                continue;
            }
            let order = Arc::new(Order::of_workshop(song));
            lock(&self.line).orders.push_back(order.clone());
            if let Some(said) = &song.refused
                && !self.refused(&order, Failure::new(Reason::Bot, Some(said.clone())), &holding)
            {
                return Ok(());
            }
            let orders = self.clone();
            std::thread::spawn(move || orders.run(&order));
        }
        let mut line = lock(&self.line);
        // Taken out in the Workshop, or given a file there. The first one may be asking just now: it looks for itself
        let asks = usize::from(line.until.is_none());
        let is_there = |order: &Order| held.songs.iter().any(|song| song.id == order.session());
        let gone: Vec<_> =
            line.orders.iter().skip(asks).filter(|order| order.guest.is_none() && !is_there(order)).cloned().collect();
        for order in gone {
            order.reach(Step::Stopped);
            line.orders.retain(|it| !Arc::ptr_eq(it, &order));
        }
        if line.waits() {
            return Ok(());
        }
        let Some(first) = line.orders.front() else {
            drop(line);
            return api.release();
        };
        // One that was refused is first put back in the queue, by its own thread
        let session = first.session();
        if held.songs.iter().any(|song| song.id == session && song.refused.is_none()) {
            line.until = None;
            drop(line);
            api.allow(&session)?;
        }
        Ok(())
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
            Make::Start { source, client, words, singers } => {
                let singer = self.host.singer(&client).ok_or(Refused::Gone)?;
                if let Some(port) = self.host.port()
                    && let Err(failure) = self.folder(&Workshop(port))
                {
                    log_failure("A phone's order", &failure);
                    return Err(failure.into());
                }
                let id = token();
                self.host.name_singers(&id, &client, &next_singers(singers)).map_err(Refused::Singers)?;
                let mut known = lock(&self.sources);
                let source = known.iter().position(|(id, _)| id == &source).and_then(|at| known.remove(at));
                drop(known);
                let Some((_, source)) = source else {
                    self.host.forget_singers(&id);
                    return Err(Refused::Gone);
                };
                let job = new_job(id, source.title.clone());
                let order = Arc::new(Order {
                    guest: Some(Guest { client, singer }),
                    language: self.host.language(),
                    source,
                    words: Mutex::new(words),
                    session: Mutex::default(),
                    has_video: AtomicBool::default(),
                    publishing: Mutex::default(),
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
            Make::Singers { id, singers } => {
                let order = self.order(&id)?;
                // Just going into the queue
                let _publishing = order.publishing.try_lock().map_err(|_| Refused::Busy)?;
                if let Some(guest) = &order.guest
                    && !matches!(order.step(), Step::Queued | Step::Stopped)
                {
                    if singers.is_empty() {
                        return Err(Refused::Singers(QueueRefused::Singers));
                    }
                    self.host.name_singers(&id, &guest.client, &next_singers(singers)).map_err(Refused::Singers)?;
                }
                Ok(Made::Job(self.view(&order)))
            }
            Make::Status { id } => Ok(Made::Job(self.view(&*self.order(&id)?))),
            Make::Stop { id } => {
                let order = self.order(&id)?;
                let _publishing = lock(&order.publishing);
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
        job.singers = self.host.singers(&job.id).iter().map(PhoneNamed::from).collect();
        let line = lock(&self.line);
        let is_in_line = !is_over(job.step) && line.orders.iter().any(|it| std::ptr::eq(&**it, order));
        if let Some(wait_sec) = line.wait_sec().filter(|_| is_in_line) {
            (job.step, job.wait_sec) = (Step::Waiting, Some(wait_sec));
        }
        job
    }

    fn engine(&self) -> Result<Workshop, Failure> {
        self.host.start_engine().map(Workshop).map_err(|said| Failure::new(Reason::Engine, Some(said)))
    }

    fn folder(&self, api: &Workshop) -> Result<PathBuf, Failure> {
        let folder = api.folder()?;
        self.host.check_folder(&folder)?;
        Ok(folder)
    }

    fn begin(self: &Arc<Self>, order: Arc<Order>) -> Made {
        if !order.has_video() {
            let mut line = lock(&self.line);
            // Tried again in the Workshop before: from now on it is the phone's again
            let session = lock(&order.session).clone();
            line.orders.retain(|it| it.guest.is_some() || *lock(&it.session) != session);
            if line.orders.is_empty() && !line.waits() {
                line.is_open();
                line.until = None;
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
                self.forget(order);
                if !failure.retry {
                    self.host.forget_singers(&order.id());
                }
                return order.fail(failure);
            }
            if !self.refused(order, failure, &lock(&self.holding)) {
                return;
            }
        }
        self.leave(order);
        if is_over(order.step()) {
            self.host.forget_singers(&order.id());
        }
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

    /// YouTube refused one of the line. `false`: once too often, and all of them have failed.
    fn refused(&self, order: &Order, failure: Failure, _holding: &MutexGuard<()>) -> bool {
        let mut line = lock(&self.line);
        // Asked at once, before its time: that time stays
        if let Some(planned) = line.planned.take().filter(|planned| *planned > Instant::now()) {
            log::warn!("YouTube refused session {} again; asked again when it was planned", order.session());
            line.until = Some(planned);
            return true;
        }
        line.refused += 1;
        let (tried, session) = (line.refused, order.session());
        if let Some(wait) = self.pace.waits.get(tried - 1) {
            log::warn!("YouTube refused session {session}, {tried} times now; asked again in {} s", wait.as_secs());
            line.until = Some(Instant::now() + *wait);
            return true;
        }
        let all = std::mem::take(&mut *line).orders;
        drop(line);
        let said = failure.said.as_deref().unwrap_or_default();
        if let Some(Err(e)) = self.host.port().map(|port| Workshop(port).fail_held(said)) {
            log::warn!("The Workshop's downloads that wait for YouTube go on waiting: {e:?}");
        }
        all.iter().for_each(|order| order.fail(failure.clone()));
        false
    }

    /// One of the Workshop that could not be tried again stands there as failed, and is not taken for refused once more.
    fn forget(&self, order: &Order) {
        if order.guest.is_none()
            && let Some(Err(e)) = self.host.port().map(|port| Workshop(port).forget(&order.session()))
        {
            log::warn!("The engine still counts session {} as refused: {e:?}", order.session());
        }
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
            let folder = match order.guest {
                Some(_) => self.folder(&api)?,
                None => PathBuf::new(),
            };
            let words = lock(&order.words).clone();
            let session = lock(&order.session).clone();
            let goes_on = match &session {
                Some(session) if order.guest.is_none() && api.item(session)?.is_none() => {
                    order.reach(Step::Stopped);
                    return Ok(());
                }
                Some(session) => api.again(session, &order.language, words.clone(), order.guest.is_none())?,
                None => false,
            };
            if !goes_on {
                // Not seen in the engine before it is known here
                let _holding = lock(&self.holding);
                *lock(&order.session) = None;
                let new = api.start(&order.source, &order.language, words)?;
                *lock(&order.session) = Some(new);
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
                lock(&self.line).is_open();
            }
            // The Workshop makes the rest
            let Some(guest) = &order.guest else {
                if order.has_video() {
                    return Ok(());
                }
                continue;
            };
            if let Some(chart) = item["song_path"].as_str().filter(|_| item["state"] == "ready") {
                // Not stopped in the middle of it
                let _publishing = lock(&order.publishing);
                if !is_over(order.step()) {
                    self.host.publish(folder, chart, &order.id(), &guest.client, &guest.singer)?;
                    order.reach(Step::Queued);
                }
                return Ok(());
            }
            order.reach(step);
        }
        Ok(())
    }
}

impl Order {
    fn of_workshop(song: &Held) -> Self {
        let title = song.title.clone();
        let job = new_job(token(), title.clone());
        Self {
            guest: None,
            language: String::new(),
            source: Source { url: String::new(), artist: String::new(), title },
            words: Mutex::default(),
            session: Mutex::new(Some(song.id.clone())),
            has_video: AtomicBool::default(),
            publishing: Mutex::default(),
            job: Mutex::new(job),
        }
    }

    fn id(&self) -> String {
        lock(&self.job).id.clone()
    }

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
        let whose = if self.guest.is_some() { "A phone's order" } else { "A download of the Workshop" };
        log_failure(&format!("{whose}, session {},", self.session()), &failure);
        let mut job = lock(&self.job);
        if !is_over(job.step) {
            (job.step, job.failure) = (Step::Failed, Some(failure));
        }
    }
}
