use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use crate::AudioError;

/// Puts a time limit on driver calls that can block for good: on macOS, starting or stopping a stream waits for
/// CoreAudio's thread, which with some devices never comes (a SingStar dongle that a volume mixer holds).
///
/// The call cannot be cancelled, so it runs on its own thread and the caller waits only up to the timeout. A device
/// whose call still runs is "stuck": opening it fails at once until the call returns. An open that returns late is
/// closed right away, because nobody waits for it any more.
pub struct DeviceWatchdog {
    open_timeout: Duration,
    stop_timeout: Duration,
    /// Device → driver calls still running after their caller gave up.
    stuck: Arc<Mutex<HashMap<String, u32>>>,
}

impl DeviceWatchdog {
    pub fn new(open_timeout: Duration, stop_timeout: Duration) -> Self {
        Self { open_timeout, stop_timeout, stuck: Arc::default() }
    }

    pub fn is_stuck(&self, device_id: &str) -> bool {
        self.stuck.lock().unwrap().contains_key(device_id)
    }

    /// The result of `open`, or [`AudioError::NotResponding`].
    pub fn open<T: Send + 'static>(
        &self,
        device_id: &str,
        open: impl FnOnce() -> Result<T, AudioError> + Send + 'static,
    ) -> Result<T, AudioError> {
        if self.is_stuck(device_id) {
            log::warn!("{device_id} is still not responding; not opened");
            return Err(AudioError::NotResponding(device_id.to_owned()));
        }
        let result = self.run(device_id, "open", self.open_timeout, open);
        result.unwrap_or_else(|| Err(AudioError::NotResponding(device_id.to_owned())))
    }

    /// Returns after `stop`, or after the timeout with it still running.
    pub fn stop(&self, device_id: &str, stop: impl FnOnce() + Send + 'static) {
        self.run(device_id, "stop", self.stop_timeout, stop);
    }

    fn run<T: Send + 'static>(
        &self,
        device_id: &str,
        what: &'static str,
        timeout: Duration,
        call: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        let (answer, answered) = mpsc::channel();
        let gave_up = Arc::new(Mutex::new(false));
        let (stuck, late, device, since) = (self.stuck.clone(), gave_up.clone(), device_id.to_owned(), Instant::now());
        thread::spawn(move || {
            let result = call();
            let late = late.lock().unwrap();
            if !*late {
                let _ = answer.send(result);
                return;
            }
            // Closes a stream nobody wants any more; only then may the device be tried again.
            drop(result);
            let mut stuck = stuck.lock().unwrap();
            if let Some(calls) = stuck.get_mut(&device) {
                *calls -= 1;
                if *calls == 0 {
                    stuck.remove(&device);
                }
            }
            log::info!("{device} answered after {:.0} s ({what})", since.elapsed().as_secs_f64());
        });

        if let Ok(result) = answered.recv_timeout(timeout) {
            return Some(result);
        }
        let mut gave_up = gave_up.lock().unwrap();
        // It may have answered between the timeout and the lock.
        if let Ok(result) = answered.try_recv() {
            return Some(result);
        }
        *gave_up = true;
        *self.stuck.lock().unwrap().entry(device_id.to_owned()).or_default() += 1;
        log::warn!("{device_id} did not answer within {:.0} s ({what}); continuing without it", timeout.as_secs_f64());
        None
    }
}
