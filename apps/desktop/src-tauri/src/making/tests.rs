//! The orders against a stand-in engine with the answers of the real one (`creator/backend`), and a fast clock.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;

use serde_json::json;
use uk_core::players::Who;
use uk_core::songs::youtube_id;

use super::workshop::recipe;
use super::*;

const WAIT: Duration = Duration::from_millis(250);
const BOT: (&str, &str) = ("bot", "YouTube asked to confirm this isn't a bot. Wait a while, then try again.");

/// What the engine is asked, and what comes of it.
#[derive(Default)]
struct Script {
    /// Of each video, by the last letters of its id: the reasons its next runs fail with, `""` for a code that is not
    /// there. Then they work.
    fails: HashMap<String, VecDeque<(&'static str, &'static str)>>,
    /// At which state a run fails.
    fails_at: &'static str,
    items: Vec<Value>,
    /// When YouTube was asked for a video, and for which.
    downloads: Vec<(Instant, String)>,
    posts: Vec<(String, Value)>,
    /// As the engine's `processing_queue.py` holds downloads.
    hold_on_refusal: bool,
    held: bool,
    allowed: Option<String>,
    refused: Vec<String>,
    told: Vec<Value>,
    folder: String,
    search: Option<(u16, Value)>,
    is_off: bool,
    is_dead: bool,
    /// It takes requests and does not answer.
    is_stuck: bool,
}

type Engine = Arc<Mutex<Script>>;

impl Script {
    fn is_held(&self, item: &Value) -> bool {
        self.held && item["state"] == "waiting" && item["has_video"] != true && item["id"].as_str() != self.allowed.as_deref()
    }

    /// One step of the first song's work. A refusal holds the other downloads.
    fn work(&mut self) {
        let Some(at) = self.items.iter().position(|it| it["state"] != "ready" && it["state"] != "failed" && !self.is_held(it))
        else {
            return;
        };
        let Self { items, fails, fails_at, .. } = self;
        let item = &mut items[at];
        let (state, url) = (item["state"].as_str().unwrap().to_owned(), item["url"].as_str().unwrap().to_owned());
        let video = url[url.len() - 1..].to_owned();
        let mut next = match &*state {
            "waiting" if item["has_video"] == true => "lyrics",
            "waiting" => "downloading",
            "downloading" => "separating",
            "separating" => "lyrics",
            "lyrics" => "generating",
            _ => "ready",
        };
        if next == "downloading" {
            self.downloads.push((Instant::now(), video.clone()));
        }
        if state == *fails_at
            && let Some((reason, error)) = fails.get_mut(&video).and_then(VecDeque::pop_front)
        {
            item["reason"] = json!(Some(reason).filter(|reason| !reason.is_empty()));
            let key = if next == "ready" { "autosave_error" } else { "error" };
            item[key] = json!(error);
            next = if next == "ready" { next } else { "failed" };
        } else if next == "ready" {
            item["song_path"] = json!("song.txt");
        }
        item["state"] = json!(next);
        item["has_video"] = json!(item["has_video"] == true || !["waiting", "downloading"].contains(&&*state));
        if state == "downloading" {
            item["has_video"] = json!(next != "failed");
            self.allowed = None;
            if self.hold_on_refusal && item["reason"] == "bot" {
                self.held = true;
                self.refused.push(item["id"].as_str().unwrap().into());
            }
        }
    }

    fn tell_held(&mut self, body: &Value) {
        self.told.push(body.clone());
        self.hold_on_refusal |= body["hold_on_refusal"] == true;
        if let Some(sessions) = body["hold"].as_array() {
            self.held = true;
            self.refused.extend(sessions.iter().map(|id| id.as_str().unwrap().to_owned()));
        }
        if let Some(id) = body["allow"].as_str() {
            self.allowed = Some(id.into());
        }
        self.refused.retain(|id| body["forget"] != **id);
        if let Some(said) = body["fail"].as_str() {
            for at in 0..self.items.len() {
                if self.is_held(&self.items[at]) {
                    let item = &mut self.items[at];
                    (item["state"], item["error"], item["reason"]) = (json!("failed"), json!(said), json!("bot"));
                }
            }
        }
        if body["fail"].is_string() || body["release"] == true {
            (self.held, self.allowed) = (false, None);
            self.refused.clear();
        }
    }

    fn held(&self) -> Value {
        let was_refused = |it: &Value| it["state"] == "failed" && self.refused.iter().any(|id| it["id"] == **id);
        let songs = self.items.iter().filter(|it| self.held && (self.is_held(it) || was_refused(it)));
        let songs: Vec<_> = songs
            .map(|it| json!({"id":it["id"], "title":it["title"], "refused":it["error"].as_str().filter(|_| was_refused(it))}))
            .collect();
        json!({"hold_on_refusal":self.hold_on_refusal, "held":self.held, "songs":songs})
    }

    /// Somebody orders a song in the Workshop.
    fn workshop(&mut self, id: &str, video: char, state: &str) {
        self.items.push(json!({
            "id":id, "title":format!("Workshop {id}"), "url":format!("https://youtu.be/abcdefghij{video}"), "state":state,
            "has_video":state != "waiting", "autosave_error":null, "song_path":null, "error":null, "reason":null
        }));
    }

    fn state(&self, id: &str) -> &str {
        self.items.iter().find(|it| it["id"] == id).and_then(|it| it["state"].as_str()).unwrap_or("gone")
    }
}

fn answer(script: &mut Script, method: &str, path: &str, body: Value) -> (u16, Value) {
    if path == "processing-queue/downloads" {
        if method == "POST" {
            script.tell_held(&body);
        } else {
            script.work();
        }
        return (200, script.held());
    }
    if method == "POST" {
        script.posts.push((path.into(), body.clone()));
    }
    let parts: Vec<_> = path.split('/').collect();
    match (method, &parts[..]) {
        ("GET", ["song-settings"]) => (200, json!({"folder": script.folder})),
        ("POST", ["youtube", _]) => script.search.clone().unwrap_or((200, json!({"results": []}))),
        ("POST", ["new-session"]) => (200, json!({"session_id": format!("s{}", script.posts.len())})),
        ("POST", ["processing-queue", id, "retry"]) => {
            let at = script.items.iter().position(|item| item["id"] == *id);
            let url = body["settings"]["download"]["url"].as_str().map(Into::into);
            let Some(url) = url.or_else(|| Some(script.items[at?]["url"].as_str()?.to_owned())) else {
                return (404, json!({"detail": "Session not found"}));
            };
            let has_video = at.is_some_and(|at| script.items[at]["has_video"] == true);
            script.refused.retain(|it| it != id);
            let item = json!({
                "id":id, "title":"One", "url":url, "state":"waiting", "has_video":has_video, "autosave_error":null, "song_path":null
            });
            script.items.retain(|item| item["id"] != *id);
            script.items.push(item);
            (202, json!({}))
        }
        // Each look is one step of the first song's work
        ("GET", ["processing-queue"]) => {
            script.work();
            (200, json!({"items": script.items, "paused": false}))
        }
        (_, ["song-output", id]) => {
            let item = script.items.iter_mut().find(|item| item["id"] == *id).unwrap();
            (item["autosave_error"], item["reason"], item["song_path"]) = (json!(null), json!(null), json!("song.txt"));
            (200, json!({"saving": method == "POST"}))
        }
        ("DELETE", ["processing-queue", id]) => {
            script.items.retain(|item| item["id"] != *id);
            (200, json!({}))
        }
        _ => (500, json!({"detail": format!("{method} {path}")})),
    }
}

fn serve(engine: &Engine) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let engine = engine.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let Some((method, path, body)) = read(&mut stream) else { continue };
            let path = path.trim_start_matches("/api/");
            while lock(&engine).is_stuck {
                std::thread::sleep(Duration::from_millis(3));
            }
            let (status, body) = answer(&mut lock(&engine), &method, path, body);
            let body = body.to_string();
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}",
                body.len()
            );
            let _ = write!(stream, "{head}\r\n\r\n{body}");
        }
    });
    port
}

fn read(stream: &mut TcpStream) -> Option<(String, String, Value)> {
    let (mut bytes, mut part) = (Vec::new(), [0; 4096]);
    loop {
        let count = stream.read(&mut part).ok().filter(|count| *count > 0)?;
        bytes.extend_from_slice(&part[..count]);
        let Some(head) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
        let text = String::from_utf8_lossy(&bytes[..head]).to_lowercase();
        let length = text.lines().find_map(|l| l.strip_prefix("content-length: ")?.trim().parse().ok()).unwrap_or(0);
        if bytes.len() - head - 4 >= length {
            let first = String::from_utf8_lossy(&bytes[..head]).lines().next()?.to_owned();
            let mut words = first.split(' ').map(ToOwned::to_owned);
            return Some((words.next()?, words.next()?, serde_json::from_slice(&bytes[head + 4..]).unwrap_or_default()));
        }
    }
}

struct Stage {
    library: Arc<Mutex<()>>,
    lines: Arc<Mutex<Vec<YoutubeLine>>>,
    engine: Engine,
    port: u16,
    queued: Arc<Mutex<Vec<String>>>,
    singers: Mutex<HashMap<String, Vec<NextSinger>>>,
}

impl Host for Stage {
    fn port(&self) -> Option<u16> {
        (!lock(&self.engine).is_dead).then_some(self.port)
    }
    fn start_engine(&self) -> Result<u16, String> {
        self.port().ok_or("The engine did not start".into())
    }
    fn language(&self) -> String {
        "en".into()
    }
    fn singer(&self, client: &str) -> Option<String> {
        (client != "nobody").then(|| client.into())
    }
    fn check_folder(&self, _: &Path) -> Result<(), Failure> {
        if lock(&self.engine).is_off { Err(Reason::FolderOff.into()) } else { Ok(()) }
    }
    /// Nobody is the phone's own singer.
    fn name_singers(&self, order: &str, client: &str, singers: &[NextSinger]) -> Result<(), QueueRefused> {
        let own = [NextSinger { who: Who::Name(client.into()), voice: None }];
        let singers = if singers.is_empty() { &own } else { singers };
        if singers.iter().any(|one| one.who == Who::Name("Zosia".into())) {
            return Err(QueueRefused::UnknownSinger("Zosia".into()));
        }
        lock(&self.singers).insert(order.into(), singers.into());
        Ok(())
    }
    fn singers(&self, order: &str) -> Vec<NextSinger> {
        lock(&self.singers).get(order).cloned().unwrap_or_default()
    }
    fn forget_singers(&self, order: &str) {
        lock(&self.singers).remove(order);
    }
    fn publish(&self, _: &Path, _: &str, order: &str, _: &str, _: &str) -> Result<(), Failure> {
        let _library = lock(&self.library);
        let named = Host::singers(self, order).into_iter().map(|one| match one.who {
            Who::Name(name) => name,
            Who::Voice(mic) => mic.to_string(),
        });
        lock(&self.queued).push(named.collect::<Vec<_>>().join(" + "));
        Ok(())
    }
    fn line_changed(&self, line: YoutubeLine) {
        lock(&self.lines).push(line);
    }
    fn is_closing(&self) -> bool {
        false
    }
}

/// A test that hangs would hold the lock all heavy jobs share. Its end drops the sender.
fn limited() -> mpsc::Sender<()> {
    let (alive, ended) = mpsc::channel();
    let name = std::thread::current().name().unwrap_or("a test").to_owned();
    std::thread::spawn(move || {
        if ended.recv_timeout(Duration::from_secs(30)) == Err(mpsc::RecvTimeoutError::Timeout) {
            // Not `eprintln!`, which the test's output would swallow
            let _ = writeln!(std::io::stderr(), "{name} hangs: panicked after 30 s");
            std::process::exit(101);
        }
    });
    alive
}

struct Test {
    _alive: mpsc::Sender<()>,
    /// Locked: a song is just put into the library.
    library: Arc<Mutex<()>>,
    lines: Arc<Mutex<Vec<YoutubeLine>>>,
    orders: Arc<Orders>,
    engine: Engine,
    queued: Arc<Mutex<Vec<String>>>,
    _folder: tempfile::TempDir,
}

impl Test {
    fn new() -> Self {
        let alive = limited();
        let folder = tempfile::tempdir().unwrap();
        let script = Script { fails_at: "downloading", folder: folder.path().display().to_string(), ..Script::default() };
        let (engine, queued, lines) = (Arc::new(Mutex::new(script)), Arc::default(), Arc::default());
        let library = Arc::new(Mutex::new(()));
        let stage = Stage {
            library: library.clone(),
            lines: Arc::clone(&lines),
            port: serve(&engine),
            engine: engine.clone(),
            queued: Arc::clone(&queued),
            singers: Mutex::default(),
        };
        let orders = Orders::new(stage, Pace { poll: Duration::from_millis(5), waits: vec![WAIT, WAIT * 2], ask_now: WAIT * 2 });
        let test = Self { _alive: alive, library, lines, orders, engine, queued, _folder: folder };
        test.engine_is(|engine| engine.hold_on_refusal);
        test
    }

    fn engine_is(&self, so: impl Fn(&Script) -> bool) {
        let begun = Instant::now();
        while !so(&lock(&self.engine)) {
            assert!(begun.elapsed() < Duration::from_secs(10), "{:?}", lock(&self.engine).items);
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    fn waits(&self, sessions: &[&str]) {
        let begun = Instant::now();
        loop {
            let line = self.orders.youtube_line();
            if line.wait_sec.is_some() && line.sessions == sessions {
                return;
            }
            assert!(begun.elapsed() < Duration::from_secs(10), "{line:?}");
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    /// What the window and a phone may always ask is answered at once.
    fn answers_at_once(&self, job: &Job) -> YoutubeLine {
        let (orders, id, (told, answer)) = (self.orders.clone(), job.id.clone(), mpsc::channel());
        std::thread::spawn(move || {
            orders.ask_now();
            assert!(orders.request(Make::Status { id }).is_ok());
            let _ = told.send(orders.youtube_line());
        });
        answer.recv_timeout(Duration::from_secs(2)).expect("an answer at once")
    }

    /// The next runs of this video fail like this.
    fn fails(self, video: char, with: &[(&'static str, &'static str)]) -> Self {
        lock(&self.engine).fails.insert(video.into(), with.iter().copied().collect());
        self
    }

    fn at(self, state: &'static str) -> Self {
        lock(&self.engine).fails_at = state;
        self
    }

    fn order(&self, video: char) -> Result<Job, Refused> {
        let url = format!("https://youtu.be/abcdefghij{video}");
        let Made::Videos(videos) = self.orders.videos(vec![json!({"url":url, "song":{"title":"One","artist":"Two"}})]) else {
            unreachable!()
        };
        let source = videos[0].source.clone();
        self.ask(Make::Start { source, client: format!("singer {video}"), words: None, singers: vec![] })
    }

    fn ask(&self, request: Make) -> Result<Job, Refused> {
        self.orders.request(request).map(|made| match made {
            Made::Job(job) => job,
            Made::Videos(_) => panic!("a job was asked for"),
        })
    }

    fn look(&self, job: &Job) -> Job {
        self.ask(Make::Status { id: job.id.clone() }).unwrap()
    }

    fn until(&self, job: &Job, step: Step) -> Job {
        let begun = Instant::now();
        loop {
            let now = self.look(job);
            if now.step == step {
                return now;
            }
            assert!(begun.elapsed() < Duration::from_secs(10), "still {:?}, not {step:?}", now.step);
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    fn failed(&self, job: &Job) -> Failure {
        self.until(job, Step::Failed).failure.unwrap()
    }

    fn again(&self, job: &Job, words: Option<&str>) -> Job {
        self.ask(Make::Retry { id: job.id.clone(), words: words.map(Into::into) }).unwrap()
    }

    fn downloads(&self) -> Vec<(Instant, String)> {
        lock(&self.engine).downloads.clone()
    }

    fn videos(&self) -> String {
        self.downloads().into_iter().map(|(_, video)| video).collect()
    }
}

#[test]
fn only_a_search_result_can_supply_a_download() {
    let test = Test::new();
    let Made::Videos(videos) = test.orders.videos(vec![
        json!({"url":"file:///tmp/test", "song":{"title":"Bad"}}),
        json!({"url":"https://youtu.be/abcdefghijk","song":{"title":"One","artist":"Two"}}),
    ]) else {
        panic!()
    };
    assert_eq!(videos.len(), 1);
    assert!(!videos[0].source.contains("abcdefghijk"));
    let known = lock(&test.orders.sources);
    let song = &known[0].1;
    let body = recipe(song, "pl", Some("One\nTwo".into()));
    assert_eq!(body["settings"]["lyrics"], json!({"source":"text","language":"pl","text":"One\nTwo"}));
    assert_eq!(body["settings"]["download"]["url"], "https://www.youtube.com/watch?v=abcdefghijk");
    assert!(recipe(song, "pl", None)["settings"]["lyrics"]["source"].is_null());
    assert!(youtube_id::try_extract("abcdefghijk").is_some());
}

#[test]
fn ready_is_not_queued_until_the_file_is_published() {
    assert_eq!(step(&json!({"state":"ready"})), Step::Check);
    assert!(failure_of(&json!({"state":"ready"})).is_none());
    assert!(failure_of(&json!({"state":"ready","autosave_error":"disk"})).is_some());
    assert_eq!(step(&json!({"state":"separating"})), Step::Split);
    assert_eq!(step(&json!({"state":"lyrics"})), Step::Words);
    assert_eq!(step(&json!({"state":"generating"})), Step::Notes);
}

#[test]
fn every_reason_of_the_engine_reaches_the_phone() {
    for reason in Reason::ALL {
        let code = serde_json::to_value(reason).unwrap();
        let failure = failure_of(&json!({"state":"failed","error":"It says why","reason":code})).unwrap();
        assert_eq!((failure.reason, failure.said.as_deref()), (reason, Some("It says why")));
    }
    let unknown = failure_of(&json!({"state":"failed","error":"It says why","reason":"tomorrow's"})).unwrap();
    assert_eq!((unknown.reason, unknown.said.as_deref()), (Reason::Other, Some("It says why")));
}

#[test]
fn a_failure_of_the_video_is_final_and_the_next_order_goes_on() {
    let test = Test::new().fails('a', &[("private", "This video is private, so it can't be downloaded.")]);
    let (first, second) = (test.order('a').unwrap(), test.order('b').unwrap());
    let failure = test.failed(&first);
    assert_eq!((failure.reason, failure.retry), (Reason::Private, false));
    test.until(&second, Step::Queued);
    assert_eq!(*lock(&test.queued), ["singer b"]);
    assert_eq!(test.again(&first, None).step, Step::Failed, "another try is not offered, and does nothing");
    assert_eq!(test.videos(), "ab");
}

#[test]
fn what_the_app_does_not_know_is_said_in_the_engines_words() {
    let test = Test::new().fails('a', &[("", "Demucs failed: out of memory")]).at("separating");
    let failure = test.failed(&test.order('a').unwrap());
    assert_eq!(failure, Failure { reason: Reason::Other, said: Some("Demucs failed: out of memory".into()), retry: true });
}

#[test]
fn while_youtube_refuses_the_line_waits_and_one_order_asks_again() {
    let test = Test::new().fails('a', &[BOT, BOT]);
    let jobs = ['a', 'b', 'c'].map(|video| test.order(video).unwrap());
    let waiting = test.until(&jobs[0], Step::Waiting);
    assert_eq!(waiting.wait_sec, Some(1), "rounded up");
    assert_eq!(test.look(&jobs[1]).step, Step::Waiting);
    assert_eq!(test.look(&jobs[2]).step, Step::Waiting);
    assert_eq!(test.videos(), "a", "the others did not ask");
    let late = test.order('d').unwrap();
    assert_eq!(late.step, Step::Waiting, "at once, before its first look");

    for job in jobs.iter().chain([&late]) {
        test.until(job, Step::Queued);
    }
    let downloads = test.downloads();
    assert_eq!(test.videos(), "aaabcd");
    assert!(downloads[1].0 - downloads[0].0 >= WAIT);
    assert!(downloads[2].0 - downloads[1].0 >= WAIT * 2, "slower each time");
    assert_eq!(*lock(&test.queued), ["singer a", "singer b", "singer c", "singer d"]);
    let new = lock(&test.engine).posts.iter().filter(|(path, _)| path == "new-session").count();
    assert_eq!(new, 4, "a try is the same session");
}

#[test]
fn after_the_last_try_all_fail_and_try_again_keeps_the_video() {
    let test = Test::new().fails('a', &[BOT, BOT, BOT]);
    let (first, second) = (test.order('a').unwrap(), test.order('b').unwrap());
    let failure = test.failed(&first);
    assert_eq!((failure.reason, failure.retry), (Reason::Bot, true));
    assert_eq!(test.failed(&second).reason, Reason::Bot);
    assert_eq!(test.videos(), "aaa", "the second one never asked");

    test.again(&second, None);
    test.until(&second, Step::Queued);
    test.again(&first, None);
    test.until(&first, Step::Queued);
    assert_eq!(test.videos(), "aaaba");
}

#[test]
fn a_waiting_order_can_be_stopped_and_the_next_one_keeps_waiting() {
    let test = Test::new().fails('a', &[BOT]);
    let (first, second) = (test.order('a').unwrap(), test.order('b').unwrap());
    test.until(&first, Step::Waiting);
    assert_eq!(test.ask(Make::Stop { id: first.id.clone() }).unwrap().step, Step::Stopped);
    assert!(lock(&test.engine).items.is_empty(), "the Workshop forgets it");
    assert_eq!(test.look(&second).step, Step::Waiting);
    test.until(&second, Step::Queued);
    let downloads = test.downloads();
    assert_eq!(test.videos(), "ab");
    assert!(downloads[1].0 - downloads[0].0 >= WAIT);
    assert_eq!(test.look(&first).step, Step::Stopped);

    // One the engine never had
    let test = Test::new().fails('a', &[BOT]);
    let (first, second) = (test.order('a').unwrap(), test.order('b').unwrap());
    test.until(&first, Step::Waiting);
    test.ask(Make::Stop { id: second.id.clone() }).unwrap();
    test.until(&first, Step::Queued);
    assert_eq!(test.videos(), "aa");
}

#[test]
fn words_that_were_not_found_can_be_pasted_without_another_download() {
    let none = ("no_words", "No matching lyrics on LRCLIB. Open this song to choose or enter lyrics.");
    let test = Test::new().fails('a', &[none]).at("lyrics");
    let job = test.order('a').unwrap();
    assert_eq!(test.failed(&job).reason, Reason::NoWords);
    test.again(&job, Some("La la"));
    test.until(&job, Step::Queued);
    assert_eq!(test.videos(), "a");
    let (_, body) = lock(&test.engine).posts.last().cloned().unwrap();
    assert_eq!(body["settings"], json!({"lyrics":{"source":"text","language":"en","text":"La la"}}));
}

#[test]
fn a_song_that_could_not_be_written_is_only_written_again() {
    let test = Test::new().fails('a', &[("disk", "[Errno 28] No space left on device")]).at("generating");
    let job = test.order('a').unwrap();
    assert_eq!(test.failed(&job).reason, Reason::Disk);
    test.again(&job, None);
    test.until(&job, Step::Queued);
    assert_eq!(test.videos(), "a");
    assert!(lock(&test.engine).posts.last().unwrap().0.starts_with("song-output/"));
}

#[test]
fn a_song_the_workshop_threw_away_is_begun_anew() {
    let test = Test::new().fails('a', &[BOT]);
    let job = test.order('a').unwrap();
    test.until(&job, Step::Waiting);
    lock(&test.engine).items.clear();
    test.until(&job, Step::Queued);
    assert_eq!(test.videos(), "aa");
}

fn reason(refused: Refused) -> Reason {
    match refused {
        Refused::Failed(failure) => failure.reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn without_a_folder_nothing_is_begun() {
    let test = Test::new();
    lock(&test.engine).is_off = true;
    assert_eq!(reason(test.order('a').unwrap_err()), Reason::FolderOff);
    for folder in ["", "/nowhere/at/all"] {
        lock(&test.engine).folder = folder.into();
        assert_eq!(reason(test.order('a').unwrap_err()), Reason::Folder);
    }
    assert!(test.downloads().is_empty());
}

#[test]
fn an_engine_that_stopped_is_the_reason_and_another_try_goes_on() {
    let test = Test::new();
    lock(&test.engine).is_dead = true;
    let job = test.order('a').unwrap();
    let failure = test.failed(&job);
    assert_eq!((failure.reason, failure.said.as_deref()), (Reason::Engine, Some("The engine did not start")));
    lock(&test.engine).is_dead = false;
    test.again(&job, None);
    test.until(&job, Step::Queued);
}

#[test]
fn a_search_says_why_it_failed() {
    let test = Test::new();
    let search = || test.orders.request(Make::Search { query: "Waterloo".into() });
    for (status, reason_code, expected) in
        [(400, "bot", Reason::Bot), (409, "tools", Reason::Tools), (400, "offline", Reason::Offline)]
    {
        let answer = json!({"status":"error","message":"YouTube search","detail":"Why","reason":reason_code});
        lock(&test.engine).search = Some((status, answer));
        assert_eq!(reason(search().unwrap_err()), expected);
    }
    lock(&test.engine).search = Some((500, json!({"detail":"Something new"})));
    let Err(Refused::Failed(failure)) = search() else { panic!() };
    assert_eq!(failure, Failure::new(Reason::Other, Some("Something new".into())));
    lock(&test.engine).is_dead = true;
    assert_eq!(reason(search().unwrap_err()), Reason::Engine);
}

#[test]
fn a_download_of_the_workshop_that_is_refused_waits_and_the_others_behind_it() {
    let test = Test::new().fails('a', &[BOT, BOT]);
    for (id, video, state) in [("w1", 'a', "waiting"), ("w2", 'b', "waiting"), ("file", 'f', "separating")] {
        lock(&test.engine).workshop(id, video, state);
    }
    test.waits(&["w1", "w2"]);
    // A phone's order stands behind them, and is told so
    let phone = test.order('p').unwrap();
    assert_eq!(phone.step, Step::Waiting);
    assert_eq!(test.orders.youtube_line().songs, ["One"], "it has no session yet");
    // One more in the Workshop; a local file is not held up
    lock(&test.engine).workshop("w3", 'c', "waiting");
    test.engine_is(|engine| engine.state("file") == "ready");
    assert_eq!(test.videos(), "a", "nobody else asked");

    test.engine_is(|engine| ["w1", "w2", "w3"].iter().all(|id| engine.state(id) == "ready"));
    test.until(&phone, Step::Queued);
    let downloads = test.downloads();
    assert_eq!(test.videos(), "aaabpc", "one after the other, in the order they came");
    assert!(downloads[1].0 - downloads[0].0 >= WAIT);
    assert!(downloads[2].0 - downloads[1].0 >= WAIT * 2, "slower each time");
    assert_eq!(*lock(&test.queued), ["singer p"], "a song of the Workshop goes into nobody's queue");
    test.engine_is(|engine| !engine.held);
    assert_eq!(test.orders.youtube_line(), YoutubeLine::default());
}

#[test]
fn a_phones_refused_order_holds_the_workshops_downloads_too() {
    let test = Test::new().fails('a', &[BOT]);
    let phone = test.order('a').unwrap();
    test.until(&phone, Step::Waiting);
    lock(&test.engine).workshop("w1", 'b', "waiting");
    test.until(&phone, Step::Queued);
    test.engine_is(|engine| engine.state("w1") == "ready");
    let downloads = test.downloads();
    assert_eq!(test.videos(), "aab");
    assert!(downloads[1].0 - downloads[0].0 >= WAIT);
}

#[test]
fn after_the_last_try_the_workshops_downloads_fail_and_begin_a_new_line() {
    let test = Test::new().fails('a', &[BOT, BOT, BOT, BOT]);
    lock(&test.engine).workshop("w1", 'a', "waiting");
    lock(&test.engine).workshop("w2", 'b', "waiting");
    let failed = |engine: &Script| !engine.held && ["w1", "w2"].iter().all(|id| engine.state(id) == "failed");
    test.engine_is(failed);
    std::thread::sleep(WAIT);
    test.engine_is(failed);
    assert_eq!(test.videos(), "aaa", "the second one never asked, and none asks by itself again");
    assert_eq!(lock(&test.engine).items[1]["reason"], "bot");
    assert_eq!(test.orders.youtube_line(), YoutubeLine::default());

    // "Try again" in the Workshop
    Workshop(test.orders.host.port().unwrap()).again("w1", "en", None, false).unwrap();
    test.waits(&["w1"]);
    test.engine_is(|engine| engine.state("w1") == "ready");
    let downloads = test.downloads();
    assert_eq!(test.videos(), "aaaaa");
    let waited = downloads[4].0 - downloads[3].0;
    assert!(waited >= WAIT && waited < WAIT * 2, "from the shortest wait again: {waited:?}");
}

#[test]
fn a_waiting_download_taken_out_in_the_workshop_leaves_the_line() {
    let test = Test::new().fails('a', &[BOT]);
    for (id, video) in [("w1", 'a'), ("w2", 'b'), ("w3", 'c')] {
        lock(&test.engine).workshop(id, video, "waiting");
    }
    test.waits(&["w1", "w2", "w3"]);
    lock(&test.engine).items.retain(|it| it["id"] != "w2");
    test.waits(&["w1", "w3"]);
    lock(&test.engine).items.retain(|it| it["id"] != "w1");
    test.waits(&["w3"]);
    test.engine_is(|engine| engine.state("w3") == "ready" && !engine.held);
    let downloads = test.downloads();
    assert_eq!(test.videos(), "ac");
    assert!(downloads[1].0 - downloads[0].0 >= WAIT, "the wait goes on without the first one");
    assert!(lock(&test.engine).posts.is_empty(), "nothing is put back in the queue");
}

#[test]
fn another_failure_of_a_waiting_download_stands_and_the_next_one_goes_on() {
    let private = ("private", "This video is private, so it can't be downloaded.");
    let test = Test::new().fails('a', &[BOT, private]);
    lock(&test.engine).workshop("w1", 'a', "waiting");
    lock(&test.engine).workshop("w2", 'b', "waiting");
    test.engine_is(|engine| engine.state("w2") == "ready" && !engine.held);
    test.engine_is(|engine| engine.state("w1") == "failed");
    assert_eq!(test.videos(), "aab");
}

#[test]
fn an_engine_that_began_again_holds_what_waits() {
    let test = Test::new().fails('a', &[BOT, BOT]);
    for (id, video) in [("w1", 'a'), ("w2", 'b'), ("w3", 'c')] {
        lock(&test.engine).workshop(id, video, "waiting");
    }
    test.waits(&["w1", "w2", "w3"]);
    {
        let mut engine = lock(&test.engine);
        (engine.held, engine.hold_on_refusal, engine.refused) = (false, true, Vec::new());
        engine.is_dead = true;
    }
    std::thread::sleep(Duration::from_millis(30));
    lock(&test.engine).is_dead = false;
    // It begins the first of its waiting downloads before the app has seen it, and no other
    test.waits(&["w1", "w3"]);
    test.engine_is(|engine| ["w1", "w2", "w3"].iter().all(|id| engine.state(id) == "ready"));
    assert_eq!(test.videos(), "abaac");
}

#[test]
fn while_a_song_is_put_into_the_library_nobody_else_waits_for_it() {
    let test = Test::new();
    let library = lock(&test.library);
    let job = test.order('a').unwrap();
    test.engine_is(|engine| engine.items.first().is_some_and(|it| it["state"] == "ready"));
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(test.answers_at_once(&job).orders.len(), 1);
    // Too late to stop it: said once it is there
    let (orders, id, (told, stopped)) = (test.orders.clone(), job.id.clone(), mpsc::channel());
    std::thread::spawn(move || drop(told.send(orders.request(Make::Stop { id }))));
    assert!(stopped.recv_timeout(Duration::from_millis(40)).is_err());
    drop(library);
    let Ok(Made::Job(job)) = stopped.recv_timeout(Duration::from_secs(2)).unwrap() else { panic!() };
    assert_eq!(job.step, Step::Queued);
    assert_eq!(*lock(&test.queued), ["singer a"]);
}

#[test]
fn while_the_engine_does_not_answer_the_line_does() {
    let test = Test::new().fails('a', &[BOT, BOT]);
    let (first, second) = (test.order('a').unwrap(), test.order('b').unwrap());
    test.until(&first, Step::Waiting);
    lock(&test.engine).is_stuck = true;
    std::thread::sleep(Duration::from_millis(40));
    // Asks at once, too: from here on the first one is with the engine that does not answer
    assert_eq!(test.answers_at_once(&first).songs, ["One"]);
    std::thread::sleep(Duration::from_millis(40));
    test.answers_at_once(&second);
    lock(&test.engine).is_stuck = false;
    test.until(&first, Step::Queued);
    test.until(&second, Step::Queued);
}

#[test]
fn asked_at_once_the_first_one_tries_and_the_planned_time_stays() {
    let test = Test::new().fails('a', &[BOT, BOT, BOT]);
    let (first, second) = (test.order('a').unwrap(), test.order('b').unwrap());
    test.orders.ask_now();
    test.until(&first, Step::Waiting);
    let begun = test.downloads()[0].0;
    test.orders.ask_now();
    let asked = Instant::now();
    while test.downloads().len() < 2 {
        assert!(asked.elapsed() < WAIT / 2, "not at once");
        std::thread::sleep(Duration::from_millis(3));
    }
    test.until(&first, Step::Waiting);
    // Again within its minute: nothing
    test.orders.ask_now();
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(test.videos(), "aa");
    test.until(&second, Step::Queued);
    let downloads = test.downloads();
    assert_eq!(test.videos(), "aaaab", "refused at once, at the planned time, and then once more after the longer wait");
    assert!(downloads[2].0 - begun >= WAIT, "never sooner than planned");
    assert!(downloads[2].0 - begun < WAIT * 2, "nor later");
    assert!(downloads[3].0 - downloads[2].0 >= WAIT * 2, "the extra try did not count");
}

#[test]
fn asked_at_once_with_nobody_waiting_nothing_happens() {
    let test = Test::new();
    test.orders.ask_now();
    test.until(&test.order('a').unwrap(), Step::Queued);
    assert_eq!(test.videos(), "a");
}

#[test]
fn the_tv_is_told_when_the_line_changes_and_not_each_second() {
    let test = Test::new().fails('a', &[BOT]);
    lock(&test.engine).workshop("w1", 'a', "waiting");
    lock(&test.engine).workshop("w2", 'b', "waiting");
    test.engine_is(|engine| engine.state("w2") == "ready" && !engine.held);
    std::thread::sleep(Duration::from_millis(40));
    let lines = lock(&test.lines).clone();
    let waiting: Vec<_> = lines.iter().filter(|line| line.wait_sec.is_some()).collect();
    assert!(waiting.iter().any(|line| line.wait_sec == Some(1) && line.sessions == ["w1", "w2"]), "{lines:?}");
    assert_eq!(lines.last(), Some(&YoutubeLine::default()));
    assert!(lines.len() <= 6, "{lines:?}");
    let json = serde_json::to_value(waiting[0]).unwrap();
    assert_eq!(json["waitSec"], 1);
}

#[test]
fn the_tv_knows_who_ordered_a_song_until_it_is_made() {
    let test = Test::new().fails('a', &[BOT]);
    lock(&test.engine).workshop("w1", 'c', "waiting");
    let phone = test.order('a').unwrap();
    test.until(&phone, Step::Waiting);
    let line = test.orders.youtube_line();
    let session = lock(&test.engine).items.last().unwrap()["id"].as_str().unwrap().to_owned();
    assert_eq!(line.orders, [Ordered { session: session.clone(), by: Some("singer a".into()), remaining_sec: None }]);
    assert!(line.sessions.contains(&session));

    // Also past the download, when nothing waits any more: held there until the TV has looked
    let library = lock(&test.library);
    test.engine_is(|engine| engine.state(&session) == "ready" && engine.state("w1") == "ready");
    std::thread::sleep(Duration::from_millis(40));
    drop(library);
    test.until(&phone, Step::Queued);
    test.engine_is(|engine| !engine.held);
    std::thread::sleep(Duration::from_millis(40));
    let lines = lock(&test.lines).clone();
    assert!(lines.iter().any(|line| line.sessions.is_empty() && line.orders.len() == 1), "{lines:?}");
    assert_eq!(lines.last(), Some(&YoutubeLine::default()), "a song that is made is nobody's order any more");
    let order = serde_json::to_value(&line.orders[0]).unwrap();
    assert_eq!(order, json!({"session":session, "by":"singer a", "remainingSec":null}));
}

#[test]
fn who_sings_is_changed_while_the_song_waits_and_not_once_it_is_queued() {
    let test = Test::new().fails('a', &[BOT]);
    let job = test.order('a').unwrap();
    let sung = |names: &[&str]| -> Vec<_> {
        names.iter().map(|name| PhoneNamed { name: Some((*name).into()), mic: None, voice: None }).collect()
    };
    let change = |names: &[&str]| test.ask(Make::Singers { id: job.id.clone(), singers: sung(names) });
    assert_eq!(job.singers, sung(&["singer a"]));
    test.until(&job, Step::Waiting);
    assert_eq!(change(&["Ania", "Ben"]).unwrap().singers, sung(&["Ania", "Ben"]));
    assert!(matches!(change(&["Zosia"]), Err(Refused::Singers(QueueRefused::UnknownSinger(_)))));
    assert!(matches!(change(&[]), Err(Refused::Singers(QueueRefused::Singers))));
    test.until(&job, Step::Queued);
    assert_eq!(*lock(&test.queued), ["Ania + Ben"]);
    assert_eq!(change(&["Ola"]).unwrap().step, Step::Queued, "the phone is told where it is");
    assert_eq!(*lock(&test.queued), ["Ania + Ben"]);
}
