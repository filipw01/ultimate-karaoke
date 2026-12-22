//! The orders against a stand-in engine with the answers of the real one (`creator/backend`), and a fast clock.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use serde_json::json;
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
    folder: String,
    search: Option<(u16, Value)>,
    is_off: bool,
    is_dead: bool,
}

type Engine = Arc<Mutex<Script>>;

fn answer(script: &mut Script, method: &str, path: &str, body: Value) -> (u16, Value) {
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
            let state = if has_video { "lyrics" } else { "downloading" };
            if !has_video {
                script.downloads.push((Instant::now(), url[url.len() - 1..].into()));
            }
            let item = json!({"id":id, "url":url, "state":state, "has_video":has_video, "autosave_error":null, "song_path":null});
            script.items.retain(|item| item["id"] != *id);
            script.items.push(item);
            (202, json!({}))
        }
        // Each look is one step of the first song's work
        ("GET", ["processing-queue"]) => {
            let Script { items, fails, fails_at, .. } = script;
            if let Some(item) = items.iter_mut().find(|item| item["state"] != "ready" && item["state"] != "failed") {
                let (state, url) = (item["state"].as_str().unwrap().to_owned(), item["url"].as_str().unwrap().to_owned());
                let mut next = match &*state {
                    "downloading" => "separating",
                    "separating" => "lyrics",
                    "lyrics" => "generating",
                    _ => "ready",
                };
                if state == *fails_at
                    && let Some((reason, error)) = fails.get_mut(&url[url.len() - 1..]).and_then(VecDeque::pop_front)
                {
                    let reason = Some(reason).filter(|reason| !reason.is_empty());
                    item["reason"] = json!(reason);
                    let key = if next == "ready" { "autosave_error" } else { "error" };
                    item[key] = json!(error);
                    next = if next == "ready" { next } else { "failed" };
                } else if next == "ready" {
                    item["song_path"] = json!("song.txt");
                }
                item["state"] = json!(next);
                item["has_video"] = json!(state != "downloading");
            }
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
    engine: Engine,
    port: u16,
    queued: Arc<Mutex<Vec<String>>>,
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
    fn publish(&self, _: &Path, _: &str, _: &str, singer: &str) -> Result<(), Failure> {
        lock(&self.queued).push(singer.into());
        Ok(())
    }
    fn is_closing(&self) -> bool {
        false
    }
}

struct Test {
    orders: Arc<Orders>,
    engine: Engine,
    queued: Arc<Mutex<Vec<String>>>,
    _folder: tempfile::TempDir,
}

impl Test {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let script = Script { fails_at: "downloading", folder: folder.path().display().to_string(), ..Script::default() };
        let (engine, queued) = (Arc::new(Mutex::new(script)), Arc::default());
        let stage = Stage { port: serve(&engine), engine: engine.clone(), queued: Arc::clone(&queued) };
        let orders = Orders::new(stage, Pace { poll: Duration::from_millis(5), waits: vec![WAIT, WAIT * 2] });
        Self { orders, engine, queued, _folder: folder }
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
        self.ask(Make::Start { source, client: format!("singer {video}"), words: None })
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
