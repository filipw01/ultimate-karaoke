//! YouTube's streams for mpv, read in bounded pieces through libmpv's stream callback.
//!
//! Why not mpv's own download: some addresses answer only requests that say where they end, FFmpeg asks for "everything
//! from here" and gets 403; and when an address stops working in the middle of a song, only our own code can go on with
//! a new one. Both were seen (`spikes/s1-video-layer/RESULT.md`).

use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, LazyLock, Mutex, Weak};
use std::time::{Duration, Instant};

use super::streams::{YouTubeFormat, YouTubeInfo, pick};
use super::{REFUSED_MARKER, YouTubeResolver};
use crate::lock;
use crate::types::{Cancel, LoadOptions, MediaError};

/// mpv opens `uk-youtube://<number>`.
pub(crate) const SCHEME: &str = "uk-youtube";

/// What one request asks for.
const PIECE: u64 = 1 << 20;
/// Refused addresses are replaced by a new lookup this often per song: three tries in all.
const MAX_RENEWALS: u32 = 2;
const RENEWAL_DELAY: Duration = Duration::from_millis(500);
/// How long a lost connection may take to come back. mpv plays from its cache meanwhile.
const PATIENCE: Duration = Duration::from_secs(30);
/// A server error (5xx) is asked again with the same address this often before the address counts as refused.
const SERVER_ERRORS: u32 = 3;
const POLL: Duration = Duration::from_millis(50);

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    // Named, not rustls' default: that one depends on what the rest of the program is built with. `ring` lacks
    // post-quantum algorithms, hence "deprecated"; the provider that has them needs cmake to build.
    #[allow(deprecated)]
    let crypto = Arc::new(rustls::crypto::ring::default_provider());
    let tls = ureq::tls::TlsConfig::builder().unversioned_rustls_crypto_provider(crypto).build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_recv_response(Some(Duration::from_secs(8)))
        // A piece in which this runs out is continued by the next request, from the last byte that arrived.
        .timeout_recv_body(Some(Duration::from_secs(30)))
        .build()
        .into()
});

static OPEN: LazyLock<Mutex<HashMap<u64, Weak<Stream>>>> = LazyLock::new(Default::default);
static LAST_NUMBER: AtomicU64 = AtomicU64::new(0);
static STREAMS: AtomicU32 = AtomicU32::new(0);
static REQUESTS: AtomicU32 = AtomicU32::new(0);
static REFUSALS: AtomicU32 = AtomicU32::new(0);

/// What was asked of YouTube's stream servers since the program started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReaderStats {
    pub streams: u32,
    pub requests: u32,
    pub refusals: u32,
}

pub fn stats() -> ReaderStats {
    let get = |n: &AtomicU32| n.load(Ordering::Relaxed);
    ReaderStats { streams: get(&STREAMS), requests: get(&REQUESTS), refusals: get(&REFUSALS) }
}

/// Whether an answer of the stream server says that this address does not work any more.
pub fn is_refusal(status: u16) -> bool {
    matches!(status, 401 | 403 | 410) || is_server_error(status)
}

fn is_server_error(status: u16) -> bool {
    (500..600).contains(&status)
}

/// The streams of one loaded song, reachable for mpv while this exists.
pub struct SongStreams {
    pub(crate) video: Option<Arc<Stream>>,
    pub(crate) audio: Option<Arc<Stream>>,
    load: Arc<Load>,
}

/// What the picture's and the sound's stream share.
struct Load {
    resolver: YouTubeResolver,
    info: Mutex<Arc<YouTubeInfo>>,
    /// Held during a renewal, so that the second stream waits for the first one's and uses it.
    renewals: Mutex<u32>,
    failed: Mutex<Option<String>>,
}

pub(crate) struct Stream {
    load: Arc<Load>,
    number: u64,
    format_id: String,
    size: u64,
    /// The first piece, already on its way when mpv opens the stream.
    first: Mutex<Option<Piece>>,
}

impl SongStreams {
    /// Looks the video up (or takes the kept answer), chooses the streams and opens them. A refused address is looked up
    /// again here, so a song that loads has streams that answer.
    pub fn open(resolver: &YouTubeResolver, video_id: &str, options: &LoadOptions, cancel: &Cancel) -> Result<Self, MediaError> {
        let mut renewals = 0;
        loop {
            let info = resolver.resolve(video_id, cancel)?;
            let picked = pick(&info, options.video, options.audio, options.max_height)
                .ok_or_else(|| MediaError::new(format!("ERROR: [youtube] {video_id}: Requested format is not available")))?;
            let open = |f: Option<&YouTubeFormat>| f.map(|f| first_piece(f, cancel)).transpose();
            // Both at once: each takes a round trip to another server.
            let (video, audio) = std::thread::scope(|scope| {
                let audio = scope.spawn(|| open(picked.audio));
                (open(picked.video), audio.join().expect("no panic while opening a stream"))
            });
            let (video, audio) = match (video, audio) {
                (Ok(video), Ok(audio)) => (video, audio),
                (Err(Failure::Refused(why)), _) | (_, Err(Failure::Refused(why))) if renewals < MAX_RENEWALS => {
                    renewals += 1;
                    log::warn!("YouTube refused {video_id} ({why}): new lookup {renewals}/{MAX_RENEWALS}");
                    resolver.forget_answer(&info);
                    sleep(RENEWAL_DELAY, cancel)?;
                    continue;
                }
                (Err(failure), _) | (_, Err(failure)) => return Err(failure.into_error()),
            };

            let ids = (picked.video.map(|f| f.id.clone()), picked.audio.map(|f| f.id.clone()));
            let load = Arc::new(Load {
                resolver: resolver.clone(),
                info: Mutex::new(info),
                renewals: Mutex::new(renewals),
                failed: Mutex::default(),
            });
            let stream = |id: Option<String>, first: Option<Piece>| {
                id.zip(first).map(|(id, first)| Stream::register(load.clone(), id, first))
            };
            return Ok(Self { video: stream(ids.0, video), audio: stream(ids.1, audio), load });
        }
    }

    /// Why the streams ended early, if they did.
    pub(crate) fn failure(&self) -> Option<String> {
        lock(&self.load.failed).clone()
    }
}

fn first_piece(format: &YouTubeFormat, cancel: &Cancel) -> Result<Piece, Failure> {
    let start = Instant::now();
    let mut errors = 0;
    loop {
        match request(format, 0, None, cancel) {
            Err(Failure::Passing(why)) if start.elapsed() < PATIENCE / 3 => {
                errors += 1;
                log::debug!("stream {}: {why}, try {errors}", format.id);
                sleep(backoff(errors), cancel).map_err(|_| Failure::Cancelled)?;
            }
            other => return other,
        }
    }
}

impl Stream {
    fn register(load: Arc<Load>, format_id: String, first: Piece) -> Arc<Self> {
        let number = LAST_NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
        let stream = Arc::new(Self { load, number, format_id, size: first.total, first: Mutex::new(Some(first)) });
        lock(&OPEN).insert(number, Arc::downgrade(&stream));
        STREAMS.fetch_add(1, Ordering::Relaxed);
        stream
    }

    pub(crate) fn address(&self) -> String {
        format!("{SCHEME}://{}", self.number)
    }

    /// The stream behind an address mpv wants to open.
    pub(crate) fn find(address: &str) -> Option<Arc<Self>> {
        let number: u64 = address.strip_prefix(SCHEME)?.strip_prefix("://")?.parse().ok()?;
        lock(&OPEN).get(&number)?.upgrade()
    }

    pub(crate) fn reader(self: &Arc<Self>) -> StreamReader {
        let piece = lock(&self.first).take().map(|piece| (0, piece));
        StreamReader { stream: self.clone(), pos: 0, piece, chunk: vec![], chunk_pos: 0 }
    }

    /// A request that worked, at `at`: with the address known so far, or else with a new one.
    fn piece(&self, at: u64, stop: &Cancel) -> Result<Piece, String> {
        let mut start = Instant::now();
        let mut errors = 0;
        loop {
            if let Some(failed) = lock(&self.load.failed).clone() {
                return Err(failed);
            }
            let info = lock(&self.load.info).clone();
            let Some(format) = info.formats.iter().find(|f| f.id == self.format_id) else {
                return Err(self.fail("the new lookup lacks this quality".into()));
            };
            match request(format, at, Some(self.size), stop) {
                Ok(piece) if piece.total != self.size => {
                    return Err(self.fail("the new lookup leads to another file".into()));
                }
                Ok(piece) => return Ok(piece),
                Err(Failure::Cancelled) => return Err("cancelled".into()),
                Err(Failure::Refused(why)) => {
                    log::warn!("stream {} refused at byte {at} of {}: {why}", self.format_id, self.size);
                    match self.renew(&info, stop) {
                        Ok(()) => (start, errors) = (Instant::now(), 0),
                        Err(MediaError::Cancelled) => return Err("cancelled".into()),
                        Err(MediaError::Failed(renewal)) => return Err(self.fail(format!("{why}\n{renewal}"))),
                    }
                }
                Err(Failure::Passing(why)) if start.elapsed() < PATIENCE => {
                    errors += 1;
                    log::info!("stream {} at byte {at}: {why}, try {errors}", self.format_id);
                    sleep(backoff(errors), stop).map_err(|_| "cancelled".to_owned())?;
                }
                Err(Failure::Passing(why)) => return Err(self.fail(why)),
            }
        }
    }

    /// A new lookup in place of `refused`, unless the other stream has just made one.
    fn renew(&self, refused: &Arc<YouTubeInfo>, stop: &Cancel) -> Result<(), MediaError> {
        let mut renewals = lock(&self.load.renewals);
        if !Arc::ptr_eq(&lock(&self.load.info), refused) {
            return Ok(());
        }
        if *renewals >= MAX_RENEWALS {
            return Err(MediaError::new(format!("refused again after {MAX_RENEWALS} new lookups")));
        }
        *renewals += 1;
        self.load.resolver.forget_answer(refused);
        sleep(RENEWAL_DELAY, stop)?;
        let info = self.load.resolver.resolve(&refused.video_id, stop)?;
        *lock(&self.load.info) = info;
        Ok(())
    }

    /// Ends the whole song's streams: a picture that goes on without sound helps nobody.
    fn fail(&self, why: String) -> String {
        log::error!("stream {}: {why}", self.format_id);
        lock(&self.load.failed).get_or_insert(why).clone()
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        lock(&OPEN).remove(&self.number);
    }
}

/// One reader of a stream: mpv's demuxer.
pub(crate) struct StreamReader {
    stream: Arc<Stream>,
    pos: u64,
    /// The running request and the position its next chunk has.
    piece: Option<(u64, Piece)>,
    chunk: Vec<u8>,
    chunk_pos: usize,
}

impl StreamReader {
    pub fn size(&self) -> u64 {
        self.stream.size
    }

    pub fn seek(&mut self, to: u64) {
        if to != self.pos {
            self.pos = to;
            self.piece = None;
            self.chunk.clear();
            self.chunk_pos = 0;
        }
    }

    /// Fills the start of `buffer`; 0 is the end. Returns as soon as something is there.
    pub fn read(&mut self, buffer: &mut [u8], stop: &Cancel) -> Result<usize, String> {
        loop {
            if self.chunk_pos < self.chunk.len() {
                let ready = &self.chunk[self.chunk_pos..];
                let n = ready.len().min(buffer.len());
                buffer[..n].copy_from_slice(&ready[..n]);
                self.chunk_pos += n;
                self.pos += n as u64;
                return Ok(n);
            }
            if self.pos >= self.stream.size || buffer.is_empty() {
                return Ok(0);
            }
            let Some((at, piece)) = self.piece.as_mut().filter(|(at, _)| *at == self.pos) else {
                self.piece = Some((self.pos, self.stream.piece(self.pos, stop)?));
                continue;
            };
            match piece.next_chunk(stop) {
                Some(chunk) => {
                    *at += chunk.len() as u64;
                    self.chunk = chunk;
                    self.chunk_pos = 0;
                }
                None if stop.is_cancelled() => return Err("cancelled".into()),
                // Done, or broken off: the next request starts where this one ended.
                None => self.piece = None,
            }
        }
    }
}

enum Failure {
    /// This address does not work (any more).
    Refused(String),
    /// Worth another try with the same address: no connection, a timeout, "too many requests".
    Passing(String),
    Cancelled,
}

impl Failure {
    fn into_error(self) -> MediaError {
        match self {
            Self::Refused(why) | Self::Passing(why) => MediaError::Failed(why),
            Self::Cancelled => MediaError::Cancelled,
        }
    }
}

/// A request whose answer has begun; the bytes come from its thread.
struct Piece {
    total: u64,
    chunks: Receiver<Message>,
}

enum Message {
    /// The answer's status is right: the size of the whole stream.
    Begun(u64),
    Failed(Failure),
    Chunk(Vec<u8>),
}

impl Piece {
    fn next_chunk(&mut self, stop: &Cancel) -> Option<Vec<u8>> {
        match receive(&self.chunks, stop) {
            Some(Message::Chunk(chunk)) => Some(chunk),
            _ => None,
        }
    }
}

fn receive(messages: &Receiver<Message>, stop: &Cancel) -> Option<Message> {
    loop {
        match messages.recv_timeout(POLL) {
            Ok(message) => return Some(message),
            Err(RecvTimeoutError::Timeout) if !stop.is_cancelled() => {}
            Err(_) => return None,
        }
    }
}

/// Asks for one piece. The network is on a thread of its own, which ends by itself when nobody wants the piece any more:
/// a connection that has died must not hold up a host who presses stop.
fn request(format: &YouTubeFormat, at: u64, size: Option<u64>, stop: &Cancel) -> Result<Piece, Failure> {
    let last = size.map_or(at + PIECE, |size| (at + PIECE).min(size)) - 1;
    let format = format.clone();
    let (to_reader, chunks) = sync_channel(64);
    std::thread::Builder::new()
        .name("yt-piece".into())
        .spawn(move || {
            let mut server_errors = 0;
            loop {
                match download(&format, at, last, &to_reader) {
                    Ok(()) => return,
                    Err(ServerError(_)) if server_errors + 1 < SERVER_ERRORS => {
                        server_errors += 1;
                        std::thread::sleep(backoff(server_errors));
                    }
                    Err(ServerError(why)) => {
                        let _ = to_reader.send(Message::Failed(Failure::Refused(why)));
                        return;
                    }
                }
            }
        })
        .map_err(|e| Failure::Passing(e.to_string()))?;
    match receive(&chunks, stop) {
        Some(Message::Begun(total)) => Ok(Piece { total, chunks }),
        Some(Message::Failed(failure)) => Err(failure),
        _ if stop.is_cancelled() => Err(Failure::Cancelled),
        _ => Err(Failure::Passing("the request ended without an answer".into())),
    }
}

struct ServerError(String);

fn download(format: &YouTubeFormat, at: u64, last: u64, to: &SyncSender<Message>) -> Result<(), ServerError> {
    REQUESTS.fetch_add(1, Ordering::Relaxed);
    let mut request = AGENT.get(&format.url).header("Range", format!("bytes={at}-{last}"));
    for (name, value) in &format.headers {
        request = request.header(name, value);
    }
    let passing = |why: String| drop(to.send(Message::Failed(Failure::Passing(why))));
    let mut answer = match request.call() {
        Ok(answer) => answer,
        Err(error) => {
            passing(format!("no connection to YouTube's stream server, network is unreachable or slow: {error}"));
            return Ok(());
        }
    };
    let status = answer.status().as_u16();
    if status != 206 {
        let why = format!("YouTube refused the stream: HTTP error {status} ({REFUSED_MARKER})");
        if is_refusal(status) {
            REFUSALS.fetch_add(1, Ordering::Relaxed);
        }
        if is_server_error(status) {
            return Err(ServerError(why));
        }
        if status == 429 {
            passing(why);
        } else {
            let _ = to.send(Message::Failed(Failure::Refused(why)));
        }
        return Ok(());
    }
    let total = answer.headers().get("content-range").and_then(|r| r.to_str().ok()?.rsplit_once('/')?.1.parse().ok());
    let Some(total) = total else {
        passing("an answer without the size of the stream".into());
        return Ok(());
    };
    if to.send(Message::Begun(total)).is_err() {
        return Ok(());
    }
    let mut body = answer.body_mut().as_reader();
    loop {
        let mut chunk = vec![0; 32 * 1024];
        match body.read(&mut chunk) {
            Ok(n) if n > 0 => {
                chunk.truncate(n);
                if to.send(Message::Chunk(chunk)).is_err() {
                    return Ok(());
                }
            }
            // The end, or broken off: the reader asks again from where it is.
            _ => return Ok(()),
        }
    }
}

/// 0.25, 0.5, 1, 2, 4, 4 … seconds.
fn backoff(errors: u32) -> Duration {
    Duration::from_millis(250 << errors.saturating_sub(1).min(4))
}

fn sleep(time: Duration, cancel: &Cancel) -> Result<(), MediaError> {
    let start = Instant::now();
    while start.elapsed() < time {
        cancel.check()?;
        std::thread::sleep(POLL.min(time));
    }
    cancel.check()
}

#[cfg(test)]
#[path = "reader_tests.rs"]
mod tests;
