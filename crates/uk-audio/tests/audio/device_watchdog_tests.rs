//! Port of `DeviceWatchdogTests.cs`: a device whose driver never returns must not freeze the caller.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use uk_audio::AudioError;
use uk_audio::port_audio::DeviceWatchdog;

const SHORT: Duration = Duration::from_millis(200);

fn watchdog() -> DeviceWatchdog {
    DeviceWatchdog::new(SHORT, SHORT)
}

/// Stands for an opened stream: remembers that it was closed.
#[derive(Debug, Default)]
struct Line(Arc<AtomicBool>);

impl Drop for Line {
    fn drop(&mut self) {
        self.0.store(true, SeqCst);
    }
}

/// A driver call that returns only once the sender is used or dropped.
fn hanging_open(line: Line) -> (mpsc::Sender<()>, impl FnOnce() -> Result<Line, AudioError> + Send + 'static) {
    let (release, released) = mpsc::channel();
    let open = move || {
        let _ = released.recv();
        Ok(line)
    };
    (release, open)
}

fn wait_until(condition: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(2));
    }
    false
}

fn is_not_responding<T>(result: Result<T, AudioError>) -> bool {
    matches!(result, Err(AudioError::NotResponding(device)) if device == "mic")
}

#[test]
fn open_that_answers_returns_its_result() {
    assert_eq!(7, watchdog().open("mic", || Ok(7)).unwrap());
}

#[test]
fn open_that_fails_returns_the_original_error() {
    let result = watchdog().open::<Line>("mic", || Err(AudioError::Failed("refused".into())));
    assert!(matches!(result, Err(AudioError::Failed(message)) if message == "refused"));
}

#[test]
fn open_that_hangs_gives_not_responding_within_the_timeout_and_marks_the_device_stuck() {
    let dog = watchdog();
    let (_release, open) = hanging_open(Line::default());
    let start = Instant::now();

    assert!(is_not_responding(dog.open("mic", open)));

    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(dog.is_stuck("mic"));
    assert!(!dog.is_stuck("other mic"));
}

#[test]
fn open_on_a_stuck_device_fails_at_once_without_calling_the_driver() {
    let dog = watchdog();
    let (_release, open) = hanging_open(Line::default());
    assert!(is_not_responding(dog.open("mic", open)));

    let called = Arc::new(AtomicBool::new(false));
    let seen = called.clone();
    let again = dog.open("mic", move || {
        seen.store(true, SeqCst);
        Ok(Line::default())
    });

    assert!(is_not_responding(again));
    assert!(!called.load(SeqCst));
}

#[test]
fn open_that_answers_late_is_closed_and_the_device_can_be_opened_again() {
    let dog = watchdog();
    let closed = Arc::new(AtomicBool::new(false));
    let (release, open) = hanging_open(Line(closed.clone()));
    assert!(is_not_responding(dog.open("mic", open)));

    drop(release);

    assert!(wait_until(|| !dog.is_stuck("mic")));
    assert!(closed.load(SeqCst));
    assert_eq!(3, dog.open("mic", || Ok(3)).unwrap());
}

#[test]
fn stop_that_hangs_returns_within_the_timeout_and_finishes_later() {
    let dog = watchdog();
    let (release, released) = mpsc::channel::<()>();
    let finished = Arc::new(AtomicBool::new(false));
    let done = finished.clone();
    let start = Instant::now();

    dog.stop("mic", move || {
        let _ = released.recv();
        done.store(true, SeqCst);
    });

    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(dog.is_stuck("mic"));
    drop(release);
    assert!(wait_until(|| !dog.is_stuck("mic")));
    assert!(finished.load(SeqCst));
}

#[test]
fn stop_that_answers_runs_before_returning() {
    let finished = Arc::new(AtomicBool::new(false));
    let done = finished.clone();
    watchdog().stop("mic", move || done.store(true, SeqCst));
    assert!(finished.load(SeqCst));
}
