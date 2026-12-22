//! Keeps the screens on and the computer awake: no dimming, blanking, screen saver, lock or sleep while nobody touches it.
//! When, says `uk_core::playback::keep_screens_awake`.
//!
//! Windows: `SetThreadExecutionState`. macOS: an IOKit power assertion. Linux: the desktop, over D-Bus. Every request ends with
//! the program, also when it crashes. A refusal is a warning in the log, and the app goes on without it. After Ultrastar DJ's
//! `ScreenWakeLock` and `LinuxIdleInhibitor`.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::desktop::Desktop;

/// A desktop forgets a request when its power service starts again (KDE's PowerDevil after a crash or an update), and nothing
/// says so: it is made anew this often.
const RENEW: Duration = Duration::from_secs(5 * 60);
/// The one before is kept this long beside it: KDE counts a request only after five seconds.
const OVERLAP: Duration = Duration::from_secs(15);

/// While an evening is on and the app is what the TV shows, the screen stays on however long nobody does anything: they talk,
/// or eat. Behind another window, or after six hours without a song, the usual pause counts.
pub fn party_in_front(app: &AppHandle) -> bool {
    app.state::<Desktop>().books.history.is_evening_on(chrono::Utc::now())
        && app.get_webview_window("main").is_some_and(|window| window.is_focused().unwrap_or(false))
}

/// The requests are made one after the other on a thread of their own: a desktop may take seconds to answer, and Windows ends
/// a request with the thread that made it.
pub struct Awake {
    asks: Sender<Option<String>>,
    is_held: bool,
}

impl Awake {
    pub fn new() -> Self {
        Self::with(system::Request::new)
    }

    fn with<R>(request: impl Fn(&str) -> Result<R, String> + Send + 'static) -> Self {
        Self::renewing(request, RENEW, OVERLAP)
    }

    fn renewing<R>(request: impl Fn(&str) -> Result<R, String> + Send + 'static, renew: Duration, overlap: Duration) -> Self {
        let (asks, asked) = channel();
        let body = move || run(&asked, request, renew, overlap);
        std::thread::Builder::new().name("awake".into()).spawn(body).expect("the system has a thread left");
        Self { asks, is_held: false }
    }

    /// `reason`: what the system shows where it lists who keeps the computer awake.
    pub fn set(&mut self, on: bool, reason: impl FnOnce() -> String) {
        if self.is_held == on {
            return;
        }
        self.is_held = on;
        // The thread lives as long as this.
        let _ = self.asks.send(on.then(reason));
    }
}

fn run<R>(asked: &Receiver<Option<String>>, request: impl Fn(&str) -> Result<R, String>, renew: Duration, overlap: Duration) {
    let mut wanted: Option<String> = None;
    // Dropping one takes it back. The last is the newest.
    let mut held: Vec<R> = Vec::new();
    loop {
        let ask = match (&wanted, held.len()) {
            (None, _) => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
            (Some(_), 0 | 1) => asked.recv_timeout(renew),
            (Some(_), _) => asked.recv_timeout(overlap),
        };
        match ask {
            Ok(ask) => {
                held.clear();
                wanted = ask;
                match wanted.as_deref().map(&request) {
                    Some(Ok(granted)) => {
                        log::info!("The screens are kept awake");
                        held.push(granted);
                    }
                    Some(Err(e)) => log::warn!("The screens may dim or sleep during songs: {e}"),
                    None => log::info!("The screens may sleep again"),
                }
            }
            Err(RecvTimeoutError::Timeout) if held.len() > 1 => drop(held.remove(0)),
            Err(RecvTimeoutError::Timeout) => match request(wanted.as_deref().unwrap_or_default()) {
                Ok(granted) => held.push(granted),
                Err(e) => log::debug!("The request to keep the screens awake could not be made anew: {e}"),
            },
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::collections::HashMap;
    use std::time::Duration;

    use zbus::blocking::{Connection, connection::Builder};
    use zbus::zvariant::{OwnedObjectPath, Value};

    const APP: &str = "Ultimate Karaoke";
    const SCREEN_SAVER: &str = "org.freedesktop.ScreenSaver";
    const SCREEN_SAVER_PATH: &str = "/org/freedesktop/ScreenSaver";
    const PORTAL: &str = "org.freedesktop.portal.Desktop";
    const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
    const SUSPEND_AND_IDLE: u32 = 4 | 8;
    /// The portal starts with the first question. A desktop that never answers must not hold up the next one for ever.
    const ANSWERS_WITHIN: Duration = Duration::from_secs(10);

    /// It lasts as long as the connection.
    pub struct Request {
        connection: Connection,
        granted: Granted,
    }

    enum Granted {
        /// KDE, GNOME, Cinnamon, Xfce, MATE. On KDE it stops sleep too and names the app in the power applet.
        ScreenSaver(u32),
        Portal(OwnedObjectPath),
    }

    impl Request {
        pub fn new(reason: &str) -> Result<Self, String> {
            Self::on(Builder::session(), reason)
        }

        pub(super) fn on(bus: zbus::Result<Builder>, reason: &str) -> Result<Self, String> {
            let connection = bus
                .and_then(|bus| bus.method_timeout(ANSWERS_WITHIN).build())
                .map_err(|e| format!("no D-Bus session bus to ask the desktop ({e})"))?;
            let granted = screen_saver(&connection, reason).or_else(|first| {
                portal(&connection, reason).map_err(|second| format!("{SCREEN_SAVER}: {first}; portal: {second}"))
            })?;
            Ok(Self { connection, granted })
        }
    }

    fn screen_saver(connection: &Connection, reason: &str) -> zbus::Result<Granted> {
        let answer =
            connection.call_method(Some(SCREEN_SAVER), SCREEN_SAVER_PATH, Some(SCREEN_SAVER), "Inhibit", &(APP, reason))?;
        Ok(Granted::ScreenSaver(answer.body().deserialize()?))
    }

    fn portal(connection: &Connection, reason: &str) -> zbus::Result<Granted> {
        let options = HashMap::from([("reason", Value::from(reason))]);
        let no_window = "";
        let wish = &(no_window, SUSPEND_AND_IDLE, options);
        let answer =
            connection.call_method(Some(PORTAL), PORTAL_PATH, Some("org.freedesktop.portal.Inhibit"), "Inhibit", wish)?;
        Ok(Granted::Portal(answer.body().deserialize()?))
    }

    impl Drop for Request {
        fn drop(&mut self) {
            let bus = &self.connection;
            let ended = match &self.granted {
                Granted::ScreenSaver(cookie) => {
                    bus.call_method(Some(SCREEN_SAVER), SCREEN_SAVER_PATH, Some(SCREEN_SAVER), "UnInhibit", &(*cookie,))
                }
                Granted::Portal(handle) => {
                    bus.call_method(Some(PORTAL), handle, Some("org.freedesktop.portal.Request"), "Close", &())
                }
            };
            if let Err(e) = ended {
                log::debug!("Ending the request failed ({e}); closing the connection ends it");
            }
        }
    }
}

#[cfg(windows)]
mod system {
    // winbase.h. Continuous: until it is changed, instead of resetting the idle timers once.
    const SYSTEM_REQUIRED: u32 = 0x0000_0001;
    const DISPLAY_REQUIRED: u32 = 0x0000_0002;
    const CONTINUOUS: u32 = 0x8000_0000;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }

    pub struct Request(());

    impl Request {
        pub fn new(_: &str) -> Result<Self, String> {
            // SAFETY: it takes flags only. 0 is a failure, never the state before: that has CONTINUOUS.
            match unsafe { SetThreadExecutionState(CONTINUOUS | DISPLAY_REQUIRED | SYSTEM_REQUIRED) } {
                0 => Err("SetThreadExecutionState failed".into()),
                _ => Ok(Self(())),
            }
        }
    }

    impl Drop for Request {
        fn drop(&mut self) {
            // SAFETY: as above, and on the same thread.
            unsafe { SetThreadExecutionState(CONTINUOUS) };
        }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use std::ffi::{CString, c_char, c_void};
    use std::ptr::null;

    /// No display sleep while nobody touches the computer, and so no sleep of the system either.
    const PREVENT_DISPLAY_SLEEP: &str = "PreventUserIdleDisplaySleep";
    const LEVEL_ON: u32 = 255;
    const UTF8: u32 = 0x0800_0100;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithCString(allocator: *const c_void, text: *const c_char, encoding: u32) -> *const c_void;
        fn CFRelease(object: *const c_void);
    }

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPMAssertionCreateWithName(kind: *const c_void, level: u32, name: *const c_void, id: *mut u32) -> i32;
        fn IOPMAssertionRelease(id: u32) -> i32;
    }

    struct Text(*const c_void);

    impl Text {
        fn new(text: &str) -> Result<Self, String> {
            let text = CString::new(text).map_err(|e| e.to_string())?;
            // SAFETY: the text ends with a zero and outlives the call, which copies it.
            let made = unsafe { CFStringCreateWithCString(null(), text.as_ptr(), UTF8) };
            if made.is_null() { Err("no memory for a text".into()) } else { Ok(Self(made)) }
        }
    }

    impl Drop for Text {
        fn drop(&mut self) {
            // SAFETY: made by `new`, never null, released once.
            unsafe { CFRelease(self.0) };
        }
    }

    pub struct Request(u32);

    impl Request {
        pub fn new(reason: &str) -> Result<Self, String> {
            let (kind, name) = (Text::new(PREVENT_DISPLAY_SLEEP)?, Text::new(reason)?);
            let mut id = 0;
            // SAFETY: two valid CFStrings and a place for the answer.
            match unsafe { IOPMAssertionCreateWithName(kind.0, LEVEL_ON, name.0, &mut id) } {
                0 => Ok(Self(id)),
                error => Err(format!("IOPMAssertionCreateWithName: {error:#010x}")),
            }
        }
    }

    impl Drop for Request {
        fn drop(&mut self) {
            // SAFETY: an assertion of ours, released once.
            unsafe { IOPMAssertionRelease(self.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Sender, channel};
    use std::time::Duration;

    use super::*;

    struct Said(Sender<String>);

    impl Drop for Said {
        fn drop(&mut self) {
            let _ = self.0.send("released".into());
        }
    }

    #[test]
    fn it_asks_once_and_takes_it_back_once() {
        let (say, said) = channel();
        let mut awake = Awake::with(move |reason| {
            let _ = say.send(format!("held: {reason}"));
            Ok(Said(say.clone()))
        });
        awake.set(false, || unreachable!("nothing is held"));
        awake.set(true, || "singing".into());
        awake.set(true, || unreachable!("it is held already"));
        awake.set(false, || unreachable!("no reason is needed"));
        awake.set(true, || "again".into());
        drop(awake);
        let all: Vec<_> = said.iter().collect();
        assert_eq!(all, ["held: singing", "released", "held: again", "released"]);
    }

    #[test]
    fn it_is_made_anew_before_the_old_one_goes() {
        let (say, said) = channel();
        let count = std::cell::Cell::new(0);
        let request = move |_: &str| {
            count.set(count.get() + 1);
            let _ = say.send(format!("held {}", count.get()));
            Ok(Said(say.clone()))
        };
        let mut awake = Awake::renewing(request, Duration::from_millis(20), Duration::from_millis(5));
        awake.set(true, || "party".into());
        let first: Vec<_> = (0..5).map(|_| said.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
        assert_eq!(first, ["held 1", "held 2", "released", "held 3", "released"]);
        awake.set(false, String::new);
        drop(awake);
        let rest: Vec<_> = said.iter().collect();
        let (held, released) = rest.iter().partition::<Vec<_>, _>(|it| it.starts_with("held"));
        assert_eq!(held.len() + 1, released.len(), "none is left");
    }

    #[test]
    fn after_a_refusal_the_next_one_is_asked_for() {
        let (say, said) = channel();
        let mut awake = Awake::with(move |reason| {
            let _ = say.send(reason.to_owned());
            Err::<(), _>("no".into())
        });
        awake.set(true, || "1".into());
        awake.set(false, String::new);
        awake.set(true, || "2".into());
        assert_eq!(said.recv_timeout(Duration::from_secs(5)).unwrap(), "1");
        assert_eq!(said.recv_timeout(Duration::from_secs(5)).unwrap(), "2");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn without_a_bus_it_is_refused() {
        let nowhere = zbus::blocking::connection::Builder::address("unix:path=/nonexistent/uk-test-bus");
        let refused = system::Request::on(nowhere, "test").err().unwrap();
        assert!(refused.contains("no D-Bus session bus"), "{refused}");
    }

    /// The real request, held for a moment. On Linux it needs a desktop: `cargo test -- --ignored awake`.
    #[test]
    #[cfg_attr(target_os = "linux", ignore = "needs a desktop")]
    fn the_system_agrees() {
        let request = system::Request::new("Ultimate Karaoke test").unwrap();
        std::thread::sleep(Duration::from_millis(500));
        drop(request);
    }
}
