//! `client.h`, `render.h` and `stream_cb.h`, API 1.108 and 2.x: only what is used.

use std::ffi::{CStr, CString, c_char, c_double, c_int, c_ulong, c_void};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use libloading::Library;
use uk_core::localization::text;

use crate::types::MediaError;

pub type Handle = *mut c_void;

#[repr(C)]
pub struct Event {
    pub id: c_int,
    pub error: c_int,
    pub userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct EventProperty {
    pub name: *const c_char,
    pub format: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct EventLog {
    pub prefix: *const c_char,
    pub level: *const c_char,
    pub text: *const c_char,
    pub log_level: c_int,
}

#[repr(C)]
pub struct EventEnd {
    pub reason: c_int,
    pub error: c_int,
}

#[repr(C)]
pub struct RenderParam {
    pub kind: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct StreamInfo {
    pub cookie: *mut c_void,
    pub read: Option<unsafe extern "C" fn(*mut c_void, *mut c_char, u64) -> i64>,
    pub seek: Option<unsafe extern "C" fn(*mut c_void, i64) -> i64>,
    pub size: Option<unsafe extern "C" fn(*mut c_void) -> i64>,
    pub close: Option<unsafe extern "C" fn(*mut c_void)>,
    pub cancel: Option<unsafe extern "C" fn(*mut c_void)>,
}

pub type OpenStream = unsafe extern "C" fn(*mut c_void, *mut c_char, *mut StreamInfo) -> c_int;

pub mod format {
    pub const FLAG: i32 = 3;
    pub const INT64: i32 = 4;
    pub const DOUBLE: i32 = 5;
}

pub mod event {
    pub const SHUTDOWN: i32 = 1;
    pub const LOG_MESSAGE: i32 = 2;
    pub const SET_PROPERTY_REPLY: i32 = 4;
    pub const START_FILE: i32 = 6;
    pub const END_FILE: i32 = 7;
    pub const FILE_LOADED: i32 = 8;
    /// After a start and after every seek.
    pub const PLAYBACK_RESTART: i32 = 21;
    pub const PROPERTY_CHANGE: i32 = 22;
}

pub mod end_reason {
    pub const EOF: i32 = 0;
    pub const ERROR: i32 = 4;
}

pub mod render {
    pub const END: i32 = 0;
    pub const API_TYPE: i32 = 1;
    pub const SW_SIZE: i32 = 17;
    pub const SW_FORMAT: i32 = 18;
    pub const SW_STRIDE: i32 = 19;
    pub const SW_POINTER: i32 = 20;
    pub const UPDATE_FRAME: u64 = 1;
}

pub const ERROR_LOADING_FAILED: c_int = -13;

macro_rules! functions {
    ($($name:ident: fn($($argument:ty),*) $(-> $result:ty)?;)*) => {
        pub struct Api { $(pub $name: unsafe extern "C" fn($($argument),*) $(-> $result)?,)* _library: Library }

        impl Api {
            /// # Safety
            /// `library` is libmpv, so its functions have these types.
            unsafe fn find(library: Library) -> Result<Self, libloading::Error> {
                // SAFETY: promised by the caller.
                unsafe { Ok(Self { $($name: *library.get(concat!(stringify!($name), "\0").as_bytes())?,)* _library: library }) }
            }
        }
    };
}

functions! {
    mpv_client_api_version: fn() -> c_ulong;
    mpv_create: fn() -> Handle;
    mpv_initialize: fn(Handle) -> c_int;
    mpv_terminate_destroy: fn(Handle);
    mpv_set_option_string: fn(Handle, *const c_char, *const c_char) -> c_int;
    mpv_set_property_string: fn(Handle, *const c_char, *const c_char) -> c_int;
    mpv_get_property: fn(Handle, *const c_char, c_int, *mut c_void) -> c_int;
    mpv_get_property_string: fn(Handle, *const c_char) -> *mut c_char;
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
    mpv_stream_cb_add_ro: fn(Handle, *const c_char, *mut c_void, OpenStream) -> c_int;
}

const FILE_NAMES: &[&str] = if cfg!(windows) {
    &["libmpv-2.dll", "mpv-2.dll"]
} else if cfg!(target_os = "macos") {
    &["libmpv.2.dylib", "libmpv.dylib"]
} else {
    // `.so.1`: Ubuntu 22.04 (mpv 0.34).
    &["libmpv.so.2", "libmpv.so.1", "libmpv.so"]
};

static API: OnceLock<Result<Api, String>> = OnceLock::new();

pub fn load(dirs: &[PathBuf]) -> Result<&'static Api, MediaError> {
    API.get_or_init(|| find_library(dirs)).as_ref().map_err(|e| MediaError::Failed(e.clone()))
}

/// Only after [`load`] went well: every player comes from a factory, which calls it.
pub fn api() -> &'static Api {
    load(&[]).expect("libmpv is loaded")
}

fn find_library(dirs: &[PathBuf]) -> Result<Api, String> {
    let shipped = dirs.iter().flat_map(|dir| FILE_NAMES.iter().map(move |name| dir.join(name))).filter(|p| p.is_file());
    let system = FILE_NAMES.iter().map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let system = ["/opt/homebrew/lib/libmpv.2.dylib", "/usr/local/lib/libmpv.2.dylib"]
        .into_iter().map(PathBuf::from).chain(system);
    let mut reason = None;
    for path in shipped.chain(system) {
        match open(&path) {
            Ok(api) => {
                log::info!("libmpv from {}", path.display());
                return Ok(api);
            }
            // The shipped one counts: it is there but does not load, and the system says why (a missing dependency …).
            Err(error) if path.is_file() => drop(reason.get_or_insert(error)),
            Err(_) => {}
        }
    }
    Err(match reason {
        Some(reason) => format!("libmpv could not be loaded: {reason}"),
        None if cfg!(target_os = "linux") => text::get(
            "mpv.linux_missing",
            "Songs are played with mpv, which is not installed. Install it in a terminal: sudo apt install libmpv2 (on older systems: libmpv1), then start the app again.",
        ),
        None => "libmpv was not found".into(),
    })
}

fn open(path: &Path) -> Result<Api, String> {
    // SAFETY: a library with mpv's file name; loading it runs only its own initialisation.
    unsafe { Library::new(path).and_then(|library| Api::find(library)) }.map_err(|e| e.to_string())
}

pub fn version() -> String {
    // SAFETY: no arguments, callable at any time.
    let version = unsafe { (api().mpv_client_api_version)() };
    format!("{}.{}", version >> 16, version & 0xffff)
}

/// libmpv refuses to start unless LC_NUMERIC is "C", and GTK sets the user's locale.
pub fn ensure_c_numbers() {
    // SAFETY: the name is a constant, and the returned one is read before the next call.
    unsafe {
        let now = libc::setlocale(libc::LC_NUMERIC, std::ptr::null());
        if now.is_null() || CStr::from_ptr(now) != c"C" {
            libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
        }
    }
}

/// For mpv. A text with a NUL in it (no file name has one) ends there.
pub fn c(text: &str) -> CString {
    CString::new(text.split('\0').next().unwrap_or_default()).expect("no NUL is left")
}

/// # Safety
/// `text` is null or a C string.
pub unsafe fn string(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: promised by the caller.
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}

pub fn error_text(code: c_int) -> String {
    // SAFETY: mpv knows every number and returns a constant.
    unsafe { string((api().mpv_error_string)(code)) }
}

pub fn check(code: c_int, what: &str) -> Result<(), MediaError> {
    if code < 0 { Err(MediaError::new(format!("{what}: {}", error_text(code)))) } else { Ok(()) }
}
