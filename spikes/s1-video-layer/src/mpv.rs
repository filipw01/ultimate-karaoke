//! libmpv loaded at run time (no headers needed), after Ultrastar DJ's `MpvPlayer` / `LibMpv`: same options, same
//! software render loop, same shutdown order. Shared by the spikes S1 and S2 (S2 includes this file by path).
#![allow(dead_code)]

use crate::frames::{FrameBus, MAX_H, MAX_W};
use libloading::Library;
use std::ffi::{c_char, c_double, c_int, c_void, CStr, CString};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// ── client.h / render.h, API 2.x: only what is used ────────────────────────

type Handle = *mut c_void;

#[repr(C)]
struct Event {
    id: c_int,
    error: c_int,
    userdata: u64,
    data: *mut c_void,
}
#[repr(C)]
struct EventProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}
#[repr(C)]
struct EventLog {
    prefix: *const c_char,
    level: *const c_char,
    text: *const c_char,
    log_level: c_int,
}
#[repr(C)]
struct EventEnd {
    reason: c_int,
    error: c_int,
}
#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}

const FMT_FLAG: c_int = 3;
const FMT_INT64: c_int = 4;
const FMT_DOUBLE: c_int = 5;

macro_rules! api {
    ($($name:ident: fn($($a:ty),*) $(-> $r:ty)?;)*) => {
        #[allow(non_snake_case)]
        struct Api { _lib: Library, $($name: unsafe extern "C" fn($($a),*) $(-> $r)?,)* }
        impl Api {
            fn load() -> Result<Self, String> {
                let names = if cfg!(target_os = "windows") { &["libmpv-2.dll", "mpv-2.dll"][..] }
                    else if cfg!(target_os = "macos") { &["libmpv.2.dylib", "libmpv.dylib"][..] }
                    else { &["libmpv.so.2", "libmpv.so"][..] };
                let lib = names.iter().find_map(|n| unsafe { Library::new(n) }.ok()).ok_or("libmpv not found")?;
                unsafe { Ok(Self { $($name: *lib.get(concat!(stringify!($name), "\0").as_bytes()).map_err(|e| e.to_string())?,)* _lib: lib }) }
            }
        }
    };
}

api! {
    mpv_client_api_version: fn() -> std::ffi::c_ulong;
    mpv_create: fn() -> Handle;
    mpv_initialize: fn(Handle) -> c_int;
    mpv_terminate_destroy: fn(Handle);
    mpv_set_option_string: fn(Handle, *const c_char, *const c_char) -> c_int;
    mpv_set_property_string: fn(Handle, *const c_char, *const c_char) -> c_int;
    mpv_get_property_string: fn(Handle, *const c_char) -> *mut c_char;
    mpv_get_property: fn(Handle, *const c_char, c_int, *mut c_void) -> c_int;
    mpv_set_property_async: fn(Handle, u64, *const c_char, c_int, *mut c_void) -> c_int;
    mpv_observe_property: fn(Handle, u64, *const c_char, c_int) -> c_int;
    mpv_command: fn(Handle, *const *const c_char) -> c_int;
    mpv_request_log_messages: fn(Handle, *const c_char) -> c_int;
    mpv_wait_event: fn(Handle, c_double) -> *mut Event;
    mpv_free: fn(*mut c_void);
    mpv_error_string: fn(c_int) -> *const c_char;
    mpv_render_context_create: fn(*mut Handle, Handle, *mut RenderParam) -> c_int;
    mpv_render_context_set_update_callback: fn(Handle, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void);
    mpv_render_context_update: fn(Handle) -> u64;
    mpv_render_context_render: fn(Handle, *mut RenderParam) -> c_int;
    mpv_render_context_free: fn(Handle);
}

fn api() -> &'static Api {
    static API: OnceLock<Api> = OnceLock::new();
    API.get_or_init(|| Api::load().expect("libmpv"))
}

pub fn version() -> String {
    let v = unsafe { (api().mpv_client_api_version)() };
    format!("{}.{}", v >> 16, v & 0xffff)
}

fn c(s: &str) -> CString {
    CString::new(s).expect("no NUL")
}
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
}
fn err(code: c_int) -> String {
    unsafe { text((api().mpv_error_string)(code)) }
}

// ── Player ─────────────────────────────────────────────────────────────────

struct AtomicF64(AtomicU64);
impl AtomicF64 {
    const fn new() -> Self { Self(AtomicU64::new(0)) }
    fn set(&self, v: f64) { self.0.store(v.to_bits(), Relaxed) }
    fn get(&self) -> f64 { f64::from_bits(self.0.load(Relaxed)) }
}

struct Signal(Mutex<bool>, Condvar);
impl Signal {
    fn set(&self) {
        *self.0.lock().unwrap() = true;
        self.1.notify_one();
    }
    fn wait(&self, t: Duration) {
        let g = self.0.lock().unwrap();
        let (mut g, _) = self.1.wait_timeout_while(g, t, |s| !*s).unwrap();
        *g = false;
    }
}

pub struct Shared {
    time_pos: AtomicF64,
    duration: AtomicF64,
    cache_sec: AtomicF64,
    speed: AtomicF64,
    level: [AtomicF64; 2],
    paused: AtomicBool,
    for_cache: AtomicBool,
    loaded: AtomicBool,
    ended: AtomicBool,
    width: AtomicI64,
    height: AtomicI64,
    restarts: AtomicU64,
    error: Mutex<Option<String>>,
    pub log: Mutex<Vec<String>>,
    stop: AtomicBool,
    signal: Signal,
}

#[derive(Clone, Copy)]
struct SendPtr(Handle);
unsafe impl Send for SendPtr {}
unsafe impl Sync for SendPtr {}

pub struct Options<'a> {
    pub name: &'a str,
    /// Extra options set before `mpv_initialize` (an option given twice: the last one wins).
    pub extra: &'a [(&'a str, &'a str)],
    /// mpv log level to keep in `Shared::log`.
    pub log_level: &'a str,
    pub echo_log: bool,
}

pub struct Player {
    pub name: String,
    h: SendPtr,
    pub s: Arc<Shared>,
    render_ctx: SendPtr,
    render_thread: Option<JoinHandle<()>>,
    event_thread: Option<JoinHandle<()>>,
}

pub const METER: &str = "@meter:lavfi=[astats=metadata=1:reset=1:measure_overall=none:measure_perchannel=RMS_level]";

unsafe extern "C" fn on_update(p: *mut c_void) {
    (*(p as *const Shared)).signal.set();
}

impl Player {
    pub fn new(o: Options, bus: Option<Arc<FrameBus>>) -> Result<Self, String> {
        // libmpv refuses to start when LC_NUMERIC is not "C", and GTK sets the user's locale.
        unsafe { libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr()) };
        let a = api();
        let h = unsafe { (a.mpv_create)() };
        if h.is_null() {
            return Err("mpv_create failed".into());
        }
        let set = |k: &str, v: &str| {
            let e = unsafe { (a.mpv_set_option_string)(h, c(k).as_ptr(), c(v).as_ptr()) };
            if e < 0 { Err(format!("option {k}={v}: {}", err(e))) } else { Ok(()) }
        };
        for (k, v) in [
            ("terminal", "no"), ("osc", "no"), ("input-default-bindings", "no"), ("input-vo-keyboard", "no"),
            ("idle", "yes"), ("keep-open", "no"), ("hwdec", "auto-safe"),
            ("vo", if bus.is_some() { "libmpv" } else { "null" }),
            ("audio-client-name", "Ultimate Karaoke spike"), ("ytdl", "no"), ("pause", "yes"),
        ] {
            set(k, v)?;
        }
        if bus.is_none() {
            set("vid", "no")?;
        }
        for (k, v) in o.extra {
            set(k, v)?;
        }
        let e = unsafe { (a.mpv_initialize)(h) };
        if e < 0 {
            return Err(format!("mpv_initialize: {}", err(e)));
        }
        unsafe { (a.mpv_request_log_messages)(h, c(o.log_level).as_ptr()) };
        for (n, f) in [
            ("time-pos", FMT_DOUBLE), ("duration", FMT_DOUBLE), ("pause", FMT_FLAG), ("paused-for-cache", FMT_FLAG),
            ("demuxer-cache-duration", FMT_DOUBLE), ("dwidth", FMT_INT64), ("dheight", FMT_INT64), ("speed", FMT_DOUBLE),
        ] {
            unsafe { (a.mpv_observe_property)(h, 0, c(n).as_ptr(), f) };
        }

        let s = Arc::new(Shared {
            time_pos: AtomicF64::new(), duration: AtomicF64::new(), cache_sec: AtomicF64::new(), speed: AtomicF64::new(),
            level: [AtomicF64::new(), AtomicF64::new()],
            paused: AtomicBool::new(true), for_cache: AtomicBool::new(false), loaded: AtomicBool::new(false),
            ended: AtomicBool::new(false), width: AtomicI64::new(0), height: AtomicI64::new(0), restarts: AtomicU64::new(0),
            error: Mutex::new(None), log: Mutex::new(vec![]), stop: AtomicBool::new(false),
            signal: Signal(Mutex::new(false), Condvar::new()),
        });
        s.speed.set(1.0);

        let event_thread = {
            let (s, h, name, echo) = (s.clone(), SendPtr(h), o.name.to_string(), o.echo_log);
            std::thread::Builder::new().name(format!("mpv-ev:{}", o.name)).spawn(move || event_loop(h, s, name, echo)).unwrap()
        };

        let mut p = Self { name: o.name.into(), h: SendPtr(h), s, render_ctx: SendPtr(null_mut()), render_thread: None, event_thread: Some(event_thread) };
        p.set("af", METER);
        if let Some(bus) = bus {
            let mut ctx: Handle = null_mut();
            let mut params = [RenderParam { kind: 1, data: c"sw".as_ptr() as *mut _ }, RenderParam { kind: 0, data: null_mut() }];
            let e = unsafe { (a.mpv_render_context_create)(&mut ctx, h, params.as_mut_ptr()) };
            if e < 0 {
                return Err(format!("mpv_render_context_create: {}", err(e)));
            }
            p.render_ctx = SendPtr(ctx);
            unsafe { (a.mpv_render_context_set_update_callback)(ctx, Some(on_update), Arc::as_ptr(&p.s) as *mut _) };
            let (s, ctx) = (p.s.clone(), p.render_ctx);
            p.render_thread = Some(std::thread::Builder::new().name(format!("mpv-render:{}", p.name)).spawn(move || render_loop(ctx, s, bus)).unwrap());
        }
        Ok(p)
    }

    pub fn set(&self, k: &str, v: &str) {
        let e = unsafe { (api().mpv_set_property_string)(self.h.0, c(k).as_ptr(), c(v).as_ptr()) };
        if e < 0 {
            eprintln!("[{}] set {k}={v}: {}", self.name, err(e));
        }
    }
    pub fn get(&self, k: &str) -> Option<String> {
        get(self.h.0, k)
    }
    pub fn get_i64(&self, k: &str) -> i64 {
        let mut v = 0i64;
        unsafe { (api().mpv_get_property)(self.h.0, c(k).as_ptr(), FMT_INT64, &mut v as *mut _ as *mut _) };
        v
    }
    pub fn command(&self, args: &[&str]) {
        let cs: Vec<CString> = args.iter().map(|a| c(a)).collect();
        let mut ps: Vec<*const c_char> = cs.iter().map(|a| a.as_ptr()).collect();
        ps.push(std::ptr::null());
        let e = unsafe { (api().mpv_command)(self.h.0, ps.as_ptr()) };
        if e < 0 {
            eprintln!("[{}] {args:?}: {}", self.name, err(e));
        }
    }

    /// Loads paused and waits until it could start: loaded, and for a network source two seconds in the cache.
    pub fn load(&self, src: &Source, network: bool) -> Result<(), String> {
        self.s.loaded.store(false, SeqCst);
        self.s.ended.store(false, SeqCst);
        self.s.time_pos.set(0.0);
        *self.s.error.lock().unwrap() = None;
        self.set("pause", "yes");
        if let Some(ua) = src.headers.iter().find(|h| h.0.eq_ignore_ascii_case("user-agent")) {
            self.set("user-agent", &ua.1);
        }
        self.set("http-header-fields", "");
        for (k, v) in src.headers.iter().filter(|h| !h.0.eq_ignore_ascii_case("user-agent")) {
            self.command(&["change-list", "http-header-fields", "append", &format!("{k}: {v}")]);
        }
        // YouTube refuses open-ended requests on these addresses (403; measured 2026-12-16, see S2's RESULT.md) and
        // pieces near the whole file's size. FFmpeg asks in pieces since `request_size` exists (here: FFmpeg 9.0).
        self.set("stream-lavf-o", if network { std::env::var("UK_LAVF_O").as_deref().unwrap_or("request_size=1048576") } else { "" });
        self.command(&["loadfile", &src.url, "replace"]);
        let t0 = Instant::now();
        loop {
            if let Some(e) = self.s.error.lock().unwrap().clone() {
                return Err(e);
            }
            let loaded = self.s.loaded.load(SeqCst);
            if loaded && (!network || self.s.cache_sec.get() >= 2.0 || t0.elapsed() > Duration::from_secs(8)) {
                return Ok(());
            }
            if t0.elapsed() > Duration::from_secs(60) {
                return Err("nothing arrived within 60 s".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn play(&self) { self.set("pause", "no") }
    pub fn pause(&self) { self.set("pause", "yes") }
    pub fn seek(&self, sec: f64) { self.command(&["seek", &format!("{sec:.3}"), "absolute"]) }
    pub fn position(&self) -> f64 { self.s.time_pos.get() }
    pub fn duration(&self) -> f64 { self.s.duration.get() }
    pub fn cache_sec(&self) -> f64 { self.s.cache_sec.get() }
    pub fn size(&self) -> (i64, i64) { (self.s.width.load(Relaxed), self.s.height.load(Relaxed)) }
    pub fn playing(&self) -> bool {
        self.s.loaded.load(Relaxed) && !self.s.paused.load(Relaxed) && !self.s.for_cache.load(Relaxed) && !self.s.ended.load(Relaxed)
    }
    pub fn ended(&self) -> bool { self.s.ended.load(Relaxed) }
    /// How often playback (re)started: goes up once when a seek is done.
    pub fn restarts(&self) -> u64 { self.s.restarts.load(Relaxed) }
    pub fn speed(&self) -> f64 { self.s.speed.get() }
    /// Not waited for: mpv rebuilds its tempo filter for a new speed.
    pub fn set_speed(&self, mut v: f64) {
        self.s.speed.set(v);
        unsafe { (api().mpv_set_property_async)(self.h.0, 0, c("speed").as_ptr(), FMT_DOUBLE, &mut v as *mut _ as *mut _) };
    }
    /// RMS per channel, 0–1.
    pub fn levels(&self) -> [f64; 2] { [self.s.level[0].get(), self.s.level[1].get()] }

    /// DJ's `AudioDevice` setter: an open output stays on the old device until `ao-reload`; when the old device is
    /// gone there is no output to reload, so the audio track is selected again.
    pub fn set_audio_device(&self, id: &str) {
        self.set("audio-device", id);
        if self.s.loaded.load(SeqCst) {
            self.command(&["ao-reload"]);
            if self.get("current-ao").is_none() {
                self.set("aid", "no");
                self.set("aid", "auto");
            }
        }
    }

    /// Stereo onto channels `offset` and `offset + 1` of a `total`-channel output.
    pub fn set_channel_pair(&self, total: usize, offset: usize) {
        if total <= 2 {
            self.set("audio-channels", "auto-safe");
            self.set("af", METER);
        } else {
            self.set("audio-channels", &total.to_string());
            self.set("af", &format!("{METER},@route:lavfi=[pan={total}c|c{offset}=c0|c{}=c1]", offset + 1));
        }
    }

    pub fn log_lines(&self) -> Vec<String> { self.s.log.lock().unwrap().clone() }
}

impl Drop for Player {
    /// The order is strict (DJ's lessons): render thread → render context → quit → event thread → destroy.
    fn drop(&mut self) {
        let a = api();
        self.s.stop.store(true, SeqCst);
        self.s.signal.set();
        if let Some(t) = self.render_thread.take() {
            let _ = t.join();
        }
        if !self.render_ctx.0.is_null() {
            unsafe {
                (a.mpv_render_context_set_update_callback)(self.render_ctx.0, None, null_mut());
                (a.mpv_render_context_free)(self.render_ctx.0);
            }
        }
        self.command(&["quit"]);
        if let Some(t) = self.event_thread.take() {
            let _ = t.join();
        }
        unsafe { (a.mpv_terminate_destroy)(self.h.0) };
    }
}

fn get(h: Handle, k: &str) -> Option<String> {
    unsafe {
        let p = (api().mpv_get_property_string)(h, c(k).as_ptr());
        if p.is_null() {
            return None;
        }
        let s = text(p);
        (api().mpv_free)(p.cast());
        Some(s)
    }
}

fn event_loop(h: SendPtr, s: Arc<Shared>, name: String, echo: bool) {
    let a = api();
    let mut last_meter = Instant::now();
    loop {
        let ev = unsafe { &*(a.mpv_wait_event)(h.0, 0.05) };
        // af-metadata does not notify reliably: polled, as in DJ.
        if last_meter.elapsed() >= Duration::from_millis(50) {
            last_meter = Instant::now();
            poll_meter(h.0, &s);
        }
        match ev.id {
            1 => return,
            2 => {
                let m = unsafe { &*(ev.data as *const EventLog) };
                let line = unsafe { format!("[{}] {}: {}", text(m.prefix), text(m.level), text(m.text).trim_end()) };
                if echo {
                    eprintln!("{name} {line}");
                }
                s.log.lock().unwrap().push(line);
            }
            7 => {
                let e = unsafe { &*(ev.data as *const EventEnd) };
                s.loaded.store(false, SeqCst);
                if e.reason == 4 {
                    *s.error.lock().unwrap() = Some(err(e.error));
                } else if e.reason == 0 {
                    s.ended.store(true, SeqCst);
                }
            }
            8 => s.loaded.store(true, SeqCst),
            21 => {
                s.restarts.fetch_add(1, SeqCst);
            }
            22 => unsafe {
                let p = &*(ev.data as *const EventProperty);
                let some = p.format != 0 && !p.data.is_null();
                let f = || if some { *(p.data as *const f64) } else { 0.0 };
                let b = || some && *(p.data as *const c_int) != 0;
                let i = || if some { *(p.data as *const i64) } else { 0 };
                match CStr::from_ptr(p.name).to_bytes() {
                    b"time-pos" if some => s.time_pos.set(f()),
                    b"duration" => s.duration.set(f()),
                    b"demuxer-cache-duration" => s.cache_sec.set(f()),
                    b"speed" if some => s.speed.set(f()),
                    b"pause" if some => s.paused.store(b(), SeqCst),
                    b"paused-for-cache" if some => s.for_cache.store(b(), SeqCst),
                    b"dwidth" if some => s.width.store(i(), Relaxed),
                    b"dheight" if some => s.height.store(i(), Relaxed),
                    _ => {}
                }
            },
            _ => {}
        }
    }
}

fn poll_meter(h: Handle, s: &Shared) {
    if s.paused.load(Relaxed) || !s.loaded.load(Relaxed) {
        s.level[0].set(0.0);
        s.level[1].set(0.0);
        return;
    }
    let Some(json) = get(h, "af-metadata/meter") else { return };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) else { return };
    let ch = |i: usize| {
        let db = v.get(format!("lavfi.astats.{i}.RMS_level"))?.as_str()?.parse::<f64>().ok()?;
        Some(if db < -90.0 { 0.0 } else { 10f64.powf(db / 20.0) })
    };
    if let Some(l) = ch(1) {
        s.level[0].set(l);
        s.level[1].set(ch(2).unwrap_or(l));
    }
}

fn render_loop(ctx: SendPtr, s: Arc<Shared>, bus: Arc<FrameBus>) {
    let a = api();
    while !s.stop.load(SeqCst) {
        s.signal.wait(Duration::from_millis(250));
        if s.stop.load(SeqCst) || unsafe { (a.mpv_render_context_update)(ctx.0) } & 1 == 0 {
            continue;
        }
        let (w, h) = target_size(s.width.load(Relaxed), s.height.load(Relaxed));
        let frame = loop {
            if let Some(f) = bus.pool.acquire(w, h) { break Some(f) }
            if s.stop.load(SeqCst) { break None }
            std::thread::sleep(Duration::from_millis(1));
        };
        let Some(frame) = frame else { break };
        let mut size = [w as c_int, h as c_int];
        let mut stride = frame.stride;
        let mut p = [
            RenderParam { kind: 17, data: size.as_mut_ptr().cast() },
            RenderParam { kind: 18, data: c"bgr0".as_ptr() as *mut _ },
            RenderParam { kind: 19, data: (&mut stride as *mut usize).cast() },
            RenderParam { kind: 20, data: frame.ptr().cast() },
            RenderParam { kind: 0, data: null_mut() },
        ];
        // Waits for the frame's time itself (MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME is on by default).
        let e = unsafe { (a.mpv_render_context_render)(ctx.0, p.as_mut_ptr()) };
        if e < 0 {
            eprintln!("render: {}", err(e));
            continue;
        }
        bus.publish(frame);
    }
}

fn target_size(w: i64, h: i64) -> (usize, usize) {
    let (w, h) = (if w > 0 { w as f64 } else { MAX_W as f64 }, if h > 0 { h as f64 } else { MAX_H as f64 });
    let k = (MAX_W as f64 / w).min(MAX_H as f64 / h).min(1.0);
    (((w * k) as usize & !1).max(2), ((h * k) as usize & !1).max(2))
}

// ── Sources ────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Default)]
pub struct Source {
    pub url: String,
    pub headers: Vec<(String, String)>,
}

impl Source {
    pub fn file(p: &str) -> Self {
        Self { url: p.into(), headers: vec![] }
    }

    /// One lookup per video, kept in a file until its addresses expire (DJ's `YouTubeResolver`), so both spikes and
    /// every repeated run use the same answer.
    pub fn youtube(id: &str, cache_dir: &str, video: bool, audio: bool, max_h: i64) -> Result<Self, String> {
        let file = format!("{cache_dir}/yt_{id}.json");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let fresh = |j: &serde_json::Value| expiry(j).is_some_and(|e| e > now + 900);
        let cached = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(fresh);
        let j: serde_json::Value = match cached {
            Some(j) => {
                eprintln!("yt-dlp: using the kept lookup of {id}");
                j
            }
            None => {
                eprintln!("yt-dlp: LOOKUP of {id}");
                let o = std::process::Command::new("yt-dlp")
                    .args(["-J", "--no-playlist", "--no-js-runtimes", "-f", "bv*+ba/b/ba/bv*", &format!("https://www.youtube.com/watch?v={id}")])
                    .output().map_err(|e| e.to_string())?;
                if !o.status.success() {
                    return Err(String::from_utf8_lossy(&o.stderr).into_owned());
                }
                let _ = std::fs::write(&file, &o.stdout);
                serde_json::from_slice(&o.stdout).map_err(|e| e.to_string())?
            }
        };
        let s = |f: &serde_json::Value, k: &str| f[k].as_str().unwrap_or("none").to_string();
        let fs: Vec<&serde_json::Value> = j["formats"].as_array().ok_or("no formats")?.iter()
            .filter(|f| matches!(f["protocol"].as_str(), Some("https" | "http")) && f["url"].is_string()).collect();
        let rate = |f: &serde_json::Value| (f["tbr"].as_f64().or(f["abr"].as_f64()).unwrap_or(0.0) * 1000.0) as i64;
        let height = |f: &serde_json::Value| f["height"].as_i64().unwrap_or(0);
        let a = fs.iter().filter(|f| s(f, "acodec") != "none" && s(f, "vcodec") == "none").max_by_key(|f| rate(f));
        let v = fs.iter().filter(|f| s(f, "vcodec") != "none" && s(f, "acodec") == "none" && height(f) <= max_h)
            .max_by_key(|f| (s(f, "vcodec").starts_with("avc1"), height(f), rate(f)));
        let both = fs.iter().filter(|f| s(f, "vcodec") != "none" && s(f, "acodec") != "none" && height(f) <= max_h).max_by_key(|f| height(f));
        let (v, a) = match (video, audio) {
            (true, true) if v.is_some() && a.is_some() => (v, a),
            (true, false) if v.is_some() => (v, None),
            (false, true) if a.is_some() => (None, a),
            _ => (Some(both.ok_or("Requested format is not available")?), None),
        };
        for f in [v, a].into_iter().flatten() {
            eprintln!("yt stream: itag {} {}x{} {} / {} {} kbit/s", s(f, "format_id"), f["width"], f["height"], s(f, "vcodec"), s(f, "acodec"), rate(f) / 1000);
        }
        let url = |f: &serde_json::Value| f["url"].as_str().unwrap().to_string();
        let esc = |u: String| format!("%{}%{u}", u.len());
        let headers = v.or(a).unwrap()["http_headers"].as_object().map(|h| h.iter()
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default();
        Ok(Self {
            url: match (v, a) {
                (Some(v), Some(a)) => format!("edl://!no_clip;!no_chapters;{};!new_stream;!no_clip;!no_chapters;{}", esc(url(v)), esc(url(a))),
                (f, g) => url(f.or(g).unwrap()),
            },
            headers,
        })
    }
}

fn expiry(j: &serde_json::Value) -> Option<u64> {
    j["formats"].as_array()?.iter().filter_map(|f| {
        let u = f["url"].as_str()?;
        let t = &u[u.find("expire=")? + 7..];
        t[..t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len())].parse().ok()
    }).min()
}
