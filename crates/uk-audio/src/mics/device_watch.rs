use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use uk_core::players::mic_presence::{DeviceChange, diff};

use super::worker::Worker;
use crate::{AudioBackend, AudioDevice};

/// Things that record, but that nobody sings into.
const HIDDEN: [&str; 5] = ["blackhole", "loopback", "audio recorder", "screen recorder", "stereo mix"];

/// The inputs to offer a player. On Linux only sound cards: ALSA also lists a dozen names for the same default device.
pub fn offered_inputs(devices: &[AudioDevice]) -> impl Iterator<Item = &AudioDevice> {
    devices.iter().filter(|d| {
        let name = d.name.to_lowercase();
        d.is_input() && !HIDDEN.iter().any(|h| name.contains(h)) && (!cfg!(target_os = "linux") || name.contains("(hw:"))
    })
}

/// Notices microphones being plugged in and out, by reading the device list again every few seconds. While a stream is
/// open that only works on Linux, and for microphones that were there before ([`AudioBackend::live_inputs`]); an open stream
/// that dies is reported by the [`MicEngine`](super::MicEngine), and the app passes that on with [`lost`](Self::lost).
/// Dropping it ends it.
pub struct DeviceWatch {
    present: Arc<Mutex<HashSet<String>>>,
    _worker: Worker,
}

impl DeviceWatch {
    /// DJ polls every three seconds.
    pub const INTERVAL: Duration = Duration::from_secs(3);

    /// `on_change` runs on the watch's thread.
    pub fn start(
        backend: Arc<dyn AudioBackend>,
        interval: Duration,
        mut on_change: impl FnMut(DeviceChange) + Send + 'static,
    ) -> Self {
        let present = Arc::new(Mutex::new(ids(&backend.devices())));
        let known = present.clone();
        let worker = Worker::start("device watch", interval, move || {
            let now = if backend.refresh_devices() { Some(backend.devices()) } else { backend.live_inputs() };
            let Some(now) = now.map(|devices| ids(&devices)) else { return };
            let change = {
                let mut known = lock(&known);
                let change = diff(&known, &now);
                *known = now;
                change
            };
            if !change.is_empty() {
                log::info!("Input devices changed: +{:?} -{:?}", change.added, change.removed);
                on_change(change);
            }
        });
        Self { present, _worker: worker }
    }

    /// Ids of the inputs plugged in, as far as known.
    pub fn present(&self) -> HashSet<String> {
        lock(&self.present).clone()
    }

    /// An open device was unplugged: it is not reported a second time, but when it is back.
    pub fn lost(&self, device_id: &str) {
        lock(&self.present).remove(device_id);
    }
}

fn ids(devices: &[AudioDevice]) -> HashSet<String> {
    offered_inputs(devices).map(|d| d.id.clone()).collect()
}

fn lock(ids: &Mutex<HashSet<String>>) -> MutexGuard<'_, HashSet<String>> {
    ids.lock().unwrap()
}
