//! What the app does besides windows: microphones, outputs, the song and its score, the phones. Without Tauri, so that it
//! can be tested and run without a window. `README.md` says how the app wires it.
//!
//! - [`Show`]: everything below, put together and running.
//! - [`desk`]: the players' microphones, the outputs' settings, calibration, test sync, the host's microphone.
//! - [`diagnostics`]: the log and its limits, what is never written into it, memory, freezes, crash reports.
//! - [`stage`]: the song on stage from Play to the scores, over `uk-core`'s `GameScreens`.
//! - [`editor_audio`]: the sound of the editor; its interface is `packages/editor/src/audio.ts`.
//! - [`floor`]: who holds which microphone between songs, and who takes which for the next song.
//! - [`hearing`]: how late the microphones hear a generated voice, for the soak and song checks.
//! - [`history`]: every song sung, the singing sessions, what the panels show of them.
//! - [`ratings`]: what guests think of the songs, and which one they may rate now.
//! - [`ports`]: what others put in: the player of the songs, the list of speakers.
//! - [`playback`]: songs from the files and from YouTube: loading, the preview, the music between them, the pictures.
//! - [`songbook`]: the songbook for the phones: whether it runs, and what the guests and the host's phone see and may do.
//! - [`rehearsal`]: singing from files, with a clock of its own. For tests and examples.

pub mod desk;
pub mod diagnostics;
pub mod editor_audio;
pub mod floor;
pub mod hearing;
pub mod history;
mod notice;
pub mod outputs;
pub mod playback;
pub mod ports;
pub mod ratings;
pub mod rehearsal;
pub mod room;
mod show;
pub mod songbook;
pub mod stage;

pub use notice::{Notice, NoticeAction, NoticeKind};
pub use show::{Event, Parts, Show};
pub use stage::Sung;
pub use uk_core::localization::{Said, SaidArg};

use std::sync::{Mutex, MutexGuard, PoisonError};

/// What a command gives the page: the error is a text for the user.
pub type Answer<T> = Result<T, String>;

/// Who hears of events.
type Listener<T> = Box<dyn Fn(T) + Send>;

/// From a tone reaching the microphone's converter to the pitch analysis naming it, after silence: what calibrating
/// measures besides the way there. Measured by a test.
pub const RECOGNITION_MS: f64 = 53.0;

/// The clock all times of messages are on, in seconds.
pub fn core_now_sec() -> f64 {
    uk_audio::clock::now_us() / 1e6
}

/// The same in ms. The page asks for it some twenty times and takes the quickest answer, to know how its own clock
/// (`performance.now()`) compares.
pub fn core_now_ms() -> f64 {
    uk_audio::clock::now_us() / 1e3
}

/// A thread that panicked while it held a lock must not take the party down with it.
fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
