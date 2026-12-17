use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// A thread that does something at a steady rate until this is dropped. A late tick does not shift the ones after it;
/// missed ones are left out.
pub struct Worker {
    /// Dropped to stop the thread, which wakes at once.
    stop: Option<Sender<()>>,
    /// Disconnected once the thread is done.
    done: Receiver<()>,
    thread: thread::ThreadId,
}

impl Worker {
    pub fn start(name: &str, period: Duration, mut tick: impl FnMut() + Send + 'static) -> Self {
        let (stop, stopped) = channel::<()>();
        let (running, done) = channel::<()>();
        let thread = thread::Builder::new().name(name.to_owned()).spawn(move || {
            let _running = running;
            let mut due = Instant::now() + period;
            while stopped.recv_timeout(due.saturating_duration_since(Instant::now())) == Err(RecvTimeoutError::Timeout) {
                tick();
                while due <= Instant::now() {
                    due += period;
                }
            }
        });
        let thread = thread.expect("the system has a thread left").thread().id();
        Self { stop: Some(stop), done, thread }
    }
}

impl Drop for Worker {
    /// Waits for the running tick, but not for ever: it may be waiting for a lock the caller holds. Dropped from inside
    /// the tick, it does not wait at all.
    fn drop(&mut self) {
        drop(self.stop.take());
        if thread::current().id() != self.thread {
            let _ = self.done.recv_timeout(Duration::from_secs(1));
        }
    }
}
