use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use uk_core::players::mic_presence::{DeviceChange, diff};

use super::worker::Worker;
use crate::phones::is_phone;
use crate::{AudioBackend, AudioDevice, InputAccess};

/// Things that record, but that nobody sings into.
const HIDDEN: [&str; 5] = ["blackhole", "loopback", "audio recorder", "screen recorder", "stereo mix"];

/// The inputs to offer a player. On Linux only sound cards: ALSA also lists a dozen names for the same default device.
pub fn offered_inputs(devices: &[AudioDevice]) -> impl Iterator<Item = &AudioDevice> {
    devices.iter().filter(|d| {
        let name = d.name.to_lowercase();
        let is_card = !cfg!(target_os = "linux") || name.contains("(hw:") || is_phone(&d.id);
        d.is_input() && !HIDDEN.iter().any(|h| name.contains(h)) && is_card
    })
}

/// Notices microphones being plugged in and out, by reading the device list again every few seconds. While a stream is
/// open that only works on Linux ([`AudioBackend::live_inputs`]), where the list is read again only if something changed:
/// PortAudio opens every device for a moment to do it, and another program that wants one then fails. An open stream that
/// dies is reported by the [`MicEngine`](super::MicEngine), and the app passes that on with [`lost`](Self::lost). Dropping
/// it ends it.
pub struct DeviceWatch {
    present: Arc<Mutex<HashSet<String>>>,
    _worker: Worker,
}

impl DeviceWatch {
    pub const INTERVAL: Duration = Duration::from_secs(3);

    /// `on_change` runs on the watch's thread. A change without a device: how one can be had is different now
    /// ([`AudioBackend::input_access`]).
    pub fn start(
        backend: Arc<dyn AudioBackend>,
        interval: Duration,
        mut on_change: impl FnMut(DeviceChange) + Send + 'static,
    ) -> Self {
        let present = Arc::new(Mutex::new(ids(&backend.devices())));
        let known = present.clone();
        let access_of = |backend: &dyn AudioBackend, devices: &[AudioDevice]| -> Vec<(String, InputAccess)> {
            offered_inputs(devices).map(|d| (d.id.clone(), backend.input_access(&d.id))).collect()
        };
        let mut access = access_of(&*backend, &backend.devices());
        let worker = Worker::start("device watch", interval, move || {
            let live = backend.live_inputs();
            let is_as_before = live.as_ref().is_some_and(|live| {
                ids(live) == *lock(&known) && live.iter().all(|d| backend.input_access(&d.id) != InputAccess::Refused)
            });
            let now = if !is_as_before && backend.refresh_devices() { Some(backend.devices()) } else { live };
            let Some(now) = now else { return };
            let had = access_of(&*backend, &now);
            let is_had_differently = had.iter().any(|one| access.iter().any(|(id, how)| *id == one.0 && *how != one.1));
            access = had;
            let now = ids(&now);
            let change = {
                let mut known = lock(&known);
                let change = diff(&known, &now);
                *known = now;
                change
            };
            if !change.is_empty() {
                log::info!("Input devices changed: +{:?} -{:?}", change.added, change.removed);
            }
            if !change.is_empty() || is_had_differently {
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
