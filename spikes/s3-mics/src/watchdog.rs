//! Port of `PortAudio/DeviceWatchdog.cs`: a time limit on driver calls that can block for good. The call runs on its
//! own thread; a device whose call is still running is "stuck" and is not opened again until the call returns.
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

#[derive(Debug)]
pub enum OpenError<E> {
    NotResponding,
    Failed(E),
}

impl<E: fmt::Display> fmt::Display for OpenError<E> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            OpenError::NotResponding => write!(f, "the device does not respond"),
            OpenError::Failed(e) => e.fmt(f),
        }
    }
}
impl<E: fmt::Display + fmt::Debug> std::error::Error for OpenError<E> {}

pub struct DeviceWatchdog {
    open_timeout: Duration,
    stop_timeout: Duration,
    /// Device → driver calls still running after their caller gave up.
    stuck: Arc<Mutex<HashMap<String, u32>>>,
}

impl DeviceWatchdog {
    pub fn new(open_timeout: Duration, stop_timeout: Duration) -> Self {
        DeviceWatchdog { open_timeout, stop_timeout, stuck: Arc::default() }
    }

    pub fn is_stuck(&self, device: &str) -> bool {
        self.stuck.lock().unwrap().contains_key(device)
    }

    pub fn open<T: Send + 'static, E: Send + 'static>(&self, device: &str, open: impl FnOnce() -> Result<T, E> + Send + 'static) -> Result<T, OpenError<E>> {
        if self.is_stuck(device) {
            return Err(OpenError::NotResponding);
        }
        match self.run(device, self.open_timeout, open) {
            Some(r) => r.map_err(OpenError::Failed),
            None => Err(OpenError::NotResponding),
        }
    }

    /// Returns after `stop`, or after the timeout with it still running.
    pub fn stop(&self, device: &str, stop: impl FnOnce() + Send + 'static) {
        self.run(device, self.stop_timeout, stop);
    }

    fn run<T: Send + 'static>(&self, device: &str, timeout: Duration, call: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        let (tx, rx) = mpsc::channel();
        let gave_up = Arc::new(Mutex::new(false));
        let (stuck, late, name) = (self.stuck.clone(), gave_up.clone(), device.to_string());
        thread::spawn(move || {
            let result = call();
            let late = late.lock().unwrap();
            if !*late {
                let _ = tx.send(result);
                return;
            }
            // Nobody waits any more: close the stream (drop), then the device may be tried again.
            drop(result);
            let mut stuck = stuck.lock().unwrap();
            if let Some(n) = stuck.get_mut(&name) {
                *n -= 1;
                if *n == 0 {
                    stuck.remove(&name);
                }
            }
        });
        if let Ok(v) = rx.recv_timeout(timeout) {
            return Some(v);
        }
        let mut gave_up = gave_up.lock().unwrap();
        // It may have answered between the timeout and the lock.
        if let Ok(v) = rx.try_recv() {
            return Some(v);
        }
        *gave_up = true;
        *self.stuck.lock().unwrap().entry(device.to_string()).or_default() += 1;
        None
    }
}
