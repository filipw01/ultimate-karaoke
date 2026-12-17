//! A small stand-in for YouTube's stream servers on this computer, and a resolver that looks videos up there.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, Debug)]
pub enum Answer {
    Serve,
    Status(u16),
    /// The connection breaks after this many bytes of the piece.
    BreakAfter(usize),
    /// Nothing comes.
    Silence,
}

/// One request: the stream, which lookup its address is from, and the bytes asked for.
#[derive(Clone, Debug)]
pub struct Request {
    pub stream: String,
    pub lookup: u32,
    pub from: usize,
    pub to: usize,
    /// Counts the requests from 0.
    pub number: usize,
}

type Rule = Arc<dyn Fn(&Request) -> Answer + Send + Sync>;

pub struct StreamServer {
    port: u16,
    streams: Arc<HashMap<String, Vec<u8>>>,
    pub requests: Arc<Mutex<Vec<Request>>>,
    pub lookups: Arc<AtomicU32>,
}

impl StreamServer {
    /// Serves these streams (`video` and `audio`, or one of them).
    pub fn start(streams: &[(&str, Vec<u8>)], rule: impl Fn(&Request) -> Answer + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let streams: Arc<HashMap<String, Vec<u8>>> =
            Arc::new(streams.iter().map(|(name, bytes)| ((*name).into(), bytes.clone())).collect());
        let requests = Arc::new(Mutex::new(vec![]));
        let (served, seen, rule): (_, _, Rule) = (streams.clone(), requests.clone(), Arc::new(rule));
        std::thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                let (served, seen, rule) = (served.clone(), seen.clone(), rule.clone());
                std::thread::spawn(move || while serve(&connection, &served, &seen, &rule).is_some() {});
            }
        });
        Self { port, streams, requests, lookups: Arc::default() }
    }

    /// yt-dlp's answer for a video on this server; every one has new addresses.
    pub fn yt_dlp(&self) -> impl Fn(&[String]) -> String + Send + Sync + 'static {
        let (port, lookups) = (self.port, self.lookups.clone());
        let names: Vec<String> = self.streams.keys().cloned().collect();
        move |_| {
            let lookup = lookups.fetch_add(1, SeqCst) + 1;
            let formats: Vec<String> = names
                .iter()
                .map(|name| {
                    let (video, audio) = if name == "video" { ("avc1", "none") } else { ("none", "opus") };
                    format!(
                        r#"{{"format_id":"{name}","protocol":"http","url":"http://127.0.0.1:{port}/{name}/{lookup}","vcodec":"{video}","acodec":"{audio}","height":360,"http_headers":{{"X-Test":"yes"}}}}"#
                    )
                })
                .collect();
            format!(r#"{{"formats":[{}]}}"#, formats.join(","))
        }
    }

    pub fn has(&self, stream: &str) -> bool {
        self.streams.contains_key(stream)
    }

    pub fn lookups(&self) -> u32 {
        self.lookups.load(SeqCst)
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }
}

pub fn now() -> SystemTime {
    SystemTime::now()
}

fn serve(connection: &TcpStream, streams: &HashMap<String, Vec<u8>>, seen: &Mutex<Vec<Request>>, rule: &Rule) -> Option<()> {
    let mut lines = BufReader::new(connection).lines();
    let first = lines.next()?.ok()?;
    let headers: Vec<String> = lines.map_while(Result::ok).take_while(|line| !line.is_empty()).collect();
    let header = |name: &str| {
        headers.iter().find_map(|h| h.split_once(": ").filter(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v))
    };
    assert_eq!(header("x-test"), Some("yes"), "the headers of the lookup are sent");
    let mut path = first.split(' ').nth(1)?.split('/').skip(1);
    let (stream, lookup) = (path.next()?.to_owned(), path.next()?.parse().ok()?);
    let (from, to) = header("range")?.strip_prefix("bytes=")?.split_once('-')?;
    let (from, to) = (from.parse().ok()?, to.parse::<usize>().expect("a piece has an end"));
    let bytes = &streams[&stream];
    let request = {
        let mut seen = seen.lock().unwrap();
        let request = Request { stream, lookup, from, to, number: seen.len() };
        seen.push(request.clone());
        request
    };

    let mut out = connection;
    let piece = &bytes[from..(to + 1).min(bytes.len())];
    let cut = match rule(&request) {
        Answer::Serve => piece.len(),
        Answer::BreakAfter(n) => n.min(piece.len()),
        Answer::Status(status) => {
            write!(out, "HTTP/1.1 {status} No\r\nContent-Length: 0\r\n\r\n").ok()?;
            return Some(());
        }
        Answer::Silence => {
            std::thread::sleep(Duration::from_secs(20));
            return None;
        }
    };
    let total = bytes.len();
    let last = from + piece.len() - 1;
    write!(
        out,
        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {from}-{last}/{total}\r\nContent-Length: {}\r\n\r\n",
        piece.len()
    )
    .ok()?;
    out.write_all(&piece[..cut]).ok()?;
    if cut < piece.len() {
        let _ = connection.shutdown(std::net::Shutdown::Both);
        return None;
    }
    Some(())
}
