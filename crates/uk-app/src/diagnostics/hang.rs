use std::io;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::lock;

const INTERVAL: Duration = Duration::from_secs(1);

/// Whether something that is asked every second still answers. Times are on one clock of the caller's.
#[derive(Debug, Clone, Copy, Default)]
pub struct Hang {
    /// Not answered yet.
    asked: Option<Duration>,
    /// Said already that it does not answer.
    is_told: bool,
    checked: Option<Duration>,
}

impl Hang {
    pub const THRESHOLD: Duration = Duration::from_secs(2);

    /// Whether to ask again now, and how long there has been no answer, once for each hang.
    pub fn check(&mut self, now: Duration) -> (bool, Option<Duration>) {
        // Nobody checked either: the computer slept.
        let slept = self.checked.is_some_and(|before| now.saturating_sub(before) > Self::THRESHOLD);
        self.checked = Some(now);
        let Some(asked) = self.asked else {
            self.asked = Some(now);
            return (true, None);
        };
        if slept && !self.is_told {
            self.asked = Some(now);
            return (false, None);
        }
        let silent = now.saturating_sub(asked);
        if self.is_told || silent <= Self::THRESHOLD {
            return (false, None);
        }
        self.is_told = true;
        (false, Some(silent))
    }

    /// How long the hang was that is over now.
    pub fn answered(&mut self, now: Duration) -> Option<Duration> {
        let asked = self.asked.take()?;
        std::mem::take(&mut self.is_told).then(|| now.saturating_sub(asked))
    }
}

/// Logs when the window's thread, or the page, stops answering for more than two seconds, and how long that was: so a freeze
/// somebody saw once is in the log, with what happened just before.
#[derive(Clone)]
pub struct HangWatch {
    what: &'static str,
    began: Instant,
    hang: Arc<Mutex<Hang>>,
}

impl HangWatch {
    /// `ask`: gets to whom is watched, who then calls [`answered`](Self::answered). Not while it has not answered yet. False: it is
    /// gone, the watch ends.
    pub fn start(what: &'static str, ask: impl Fn(&Self) -> bool + Send + 'static) -> io::Result<Self> {
        let watch = Self { what, began: Instant::now(), hang: Arc::default() };
        let watcher = watch.clone();
        let run = move || {
            loop {
                thread::sleep(INTERVAL);
                let (is_to_ask, silent) = lock(&watcher.hang).check(watcher.began.elapsed());
                if let Some(silent) = silent {
                    log::warn!("{what} does not answer for {:.1} s", silent.as_secs_f64());
                }
                if is_to_ask && !ask(&watcher) {
                    return;
                }
            }
        };
        thread::Builder::new().name("hang log".into()).spawn(run)?;
        Ok(watch)
    }

    pub fn answered(&self) {
        let hang = lock(&self.hang).answered(self.began.elapsed());
        if let Some(hang) = hang {
            log::warn!("{} answers again after {:.1} s", self.what, hang.as_secs_f64());
        }
    }
}
