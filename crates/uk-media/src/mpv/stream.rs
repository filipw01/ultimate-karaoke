//! [`StreamReader`] as mpv's `stream_cb`.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::Mutex;

use super::api::{ERROR_LOADING_FAILED, StreamInfo};
use crate::lock;
use crate::types::Cancel;
use crate::youtube::reader::{Stream, StreamReader};

/// What `cancel` (another thread) may touch is apart from what the reading thread owns.
struct Cookie {
    reader: Mutex<StreamReader>,
    stop: Cancel,
}

/// # Safety
/// Called by mpv with a C string and a place for the answer.
pub unsafe extern "C" fn open(_: *mut c_void, address: *mut c_char, info: *mut StreamInfo) -> c_int {
    // SAFETY: promised above.
    let Some(stream) = unsafe { CStr::from_ptr(address) }.to_str().ok().and_then(Stream::find) else {
        return ERROR_LOADING_FAILED;
    };
    let cookie = Box::new(Cookie { reader: Mutex::new(stream.reader()), stop: Cancel::default() });
    // SAFETY: promised above.
    unsafe {
        *info = StreamInfo {
            cookie: Box::into_raw(cookie).cast(),
            read: Some(read),
            seek: Some(seek),
            size: Some(size),
            close: Some(close),
            cancel: Some(cancel),
        };
    }
    0
}

/// # Safety
/// `cookie` comes from [`open`] and `close` was not called yet. The same goes for the functions below.
unsafe fn cookie<'a>(cookie: *mut c_void) -> &'a Cookie {
    // SAFETY: promised above.
    unsafe { &*cookie.cast::<Cookie>() }
}

unsafe extern "C" fn read(c: *mut c_void, buffer: *mut c_char, size: u64) -> i64 {
    // SAFETY: mpv's buffer has `size` bytes.
    let (cookie, buffer) = unsafe { (cookie(c), std::slice::from_raw_parts_mut(buffer.cast::<u8>(), size as usize)) };
    lock(&cookie.reader).read(buffer, &cookie.stop).map_or(-1, |n| n as i64)
}

unsafe extern "C" fn seek(c: *mut c_void, to: i64) -> i64 {
    // SAFETY: see `cookie`.
    lock(&unsafe { cookie(c) }.reader).seek(to.max(0) as u64);
    to
}

unsafe extern "C" fn size(c: *mut c_void) -> i64 {
    // SAFETY: see `cookie`.
    lock(&unsafe { cookie(c) }.reader).size() as i64
}

unsafe extern "C" fn close(c: *mut c_void) {
    // SAFETY: the last call for this cookie.
    drop(unsafe { Box::from_raw(c.cast::<Cookie>()) });
}

unsafe extern "C" fn cancel(c: *mut c_void) {
    // SAFETY: see `cookie`.
    unsafe { cookie(c) }.stop.cancel();
}
