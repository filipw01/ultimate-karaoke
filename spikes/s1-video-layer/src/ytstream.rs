//! YouTube's streams for mpv, read in bounded pieces through libmpv's stream callback (`ukyt://<n>`).
//! Why: YouTube refuses open-ended requests on the addresses yt-dlp found here (403), and that is what FFmpeg sends by
//! default. It also refuses everything past about the first minute of the video (S2's RESULT.md); there the stream ends.
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

pub const PIECE: u64 = 1 << 20;
const TRIES: u32 = 3;

pub static REQUESTS: AtomicU64 = AtomicU64::new(0);
pub static REFUSED: AtomicU64 = AtomicU64::new(0);
pub static OPENED: AtomicU64 = AtomicU64::new(0);

type Headers = Vec<(String, String)>;
static STREAMS: LazyLock<Mutex<HashMap<u64, (String, Headers)>>> = LazyLock::new(Default::default);
static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::Agent::config_builder().http_status_as_error(false).timeout_global(Some(Duration::from_secs(15))).build().into()
});

/// Registers an address; the result is what mpv opens.
pub fn register(url: String, headers: Headers) -> String {
    let mut s = STREAMS.lock().unwrap();
    let id = s.len() as u64 + 1;
    s.insert(id, (url, headers));
    format!("ukyt://{id}")
}

struct Stream {
    url: String,
    headers: Headers,
    size: u64,
    pos: u64,
    piece: Vec<u8>,
    piece_at: u64,
    cancelled: Arc<AtomicBool>,
}

impl Stream {
    /// The piece that starts at `at`. The answer's `Content-Range` carries the size of the whole.
    fn fetch(&mut self, at: u64) -> Result<(), String> {
        let mut error = String::new();
        for n in 0..TRIES {
            if self.cancelled.load(Relaxed) {
                return Err("cancelled".into());
            }
            if n > 0 {
                std::thread::sleep(Duration::from_millis(50 << n));
            }
            REQUESTS.fetch_add(1, Relaxed);
            let last = if self.size > 0 { (at + PIECE).min(self.size) } else { at + PIECE } - 1;
            let mut r = AGENT.get(&self.url).header("Range", &format!("bytes={at}-{last}"));
            for (k, v) in &self.headers {
                r = r.header(k, v);
            }
            match r.call() {
                Ok(mut a) if a.status() == 206 => {
                    if let Some(s) = a.headers().get("content-range").and_then(|v| v.to_str().ok()?.rsplit('/').next()?.parse().ok()) {
                        self.size = s;
                    }
                    self.piece.clear();
                    match a.body_mut().as_reader().read_to_end(&mut self.piece) {
                        Ok(_) if !self.piece.is_empty() => {
                            self.piece_at = at;
                            return Ok(());
                        }
                        Ok(_) => error = "empty answer".into(),
                        Err(e) => error = e.to_string(),
                    }
                }
                Ok(a) => {
                    REFUSED.fetch_add(1, Relaxed);
                    error = format!("HTTP {}", a.status());
                }
                Err(e) => error = e.to_string(),
            }
        }
        eprintln!("ukyt: piece at {at}: {error} after {TRIES} tries");
        Err(error)
    }
}

#[repr(C)]
pub struct Info {
    cookie: *mut c_void,
    read: Option<unsafe extern "C" fn(*mut c_void, *mut c_char, u64) -> i64>,
    seek: Option<unsafe extern "C" fn(*mut c_void, i64) -> i64>,
    size: Option<unsafe extern "C" fn(*mut c_void) -> i64>,
    close: Option<unsafe extern "C" fn(*mut c_void)>,
    cancel: Option<unsafe extern "C" fn(*mut c_void)>,
}

/// What `cancel` (another thread) may touch is apart from what the reading thread owns.
struct Cookie {
    stream: Mutex<Stream>,
    cancelled: Arc<AtomicBool>,
}

const LOADING_FAILED: c_int = -13;

pub unsafe extern "C" fn open(_: *mut c_void, uri: *mut c_char, info: *mut Info) -> c_int {
    let id = CStr::from_ptr(uri).to_str().ok().and_then(|u| u.strip_prefix("ukyt://")?.parse::<u64>().ok());
    let Some((url, headers)) = id.and_then(|i| STREAMS.lock().unwrap().get(&i).cloned()) else { return LOADING_FAILED };
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut s = Stream { url, headers, size: 0, pos: 0, piece: vec![], piece_at: 0, cancelled: cancelled.clone() };
    if s.fetch(0).is_err() {
        return LOADING_FAILED;
    }
    OPENED.fetch_add(1, Relaxed);
    *info = Info {
        cookie: Box::into_raw(Box::new(Cookie { stream: Mutex::new(s), cancelled })).cast(),
        read: Some(read), seek: Some(seek), size: Some(size), close: Some(close), cancel: Some(cancel),
    };
    0
}

unsafe extern "C" fn read(c: *mut c_void, buf: *mut c_char, n: u64) -> i64 {
    let mut s = (*(c as *const Cookie)).stream.lock().unwrap();
    if s.pos >= s.size {
        return 0;
    }
    if s.pos < s.piece_at || s.pos >= s.piece_at + s.piece.len() as u64 {
        let at = s.pos;
        if s.fetch(at).is_err() {
            return -1;
        }
    }
    let from = (s.pos - s.piece_at) as usize;
    let len = (s.piece.len() - from).min(n as usize);
    std::ptr::copy_nonoverlapping(s.piece[from..].as_ptr(), buf.cast(), len);
    s.pos += len as u64;
    len as i64
}
unsafe extern "C" fn seek(c: *mut c_void, to: i64) -> i64 {
    (*(c as *const Cookie)).stream.lock().unwrap().pos = to as u64;
    to
}
unsafe extern "C" fn size(c: *mut c_void) -> i64 {
    (*(c as *const Cookie)).stream.lock().unwrap().size as i64
}
unsafe extern "C" fn close(c: *mut c_void) {
    drop(Box::from_raw(c as *mut Cookie));
}
unsafe extern "C" fn cancel(c: *mut c_void) {
    (*(c as *const Cookie)).cancelled.store(true, Relaxed);
}
