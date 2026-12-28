use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use uk_core::players::MicBinding;

use super::worker::Worker;
use super::{ANALYZE_PERIOD, MicInput, MicPace, MicPipeline, PitchSample, StreamPace};
use crate::phones::is_phone;
use crate::{AudioBackend, AudioError, AudioLine, InputAccess, InputCallback, LineStats, clock};

/// What to open for one player.
#[derive(Debug, Clone, PartialEq)]
pub struct MicSlot {
    pub player_id: i32,
    pub mic: MicBinding,
    pub input_gain: f64,
    pub threshold: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MicEvent {
    /// Every player's pitch, 30 times a second.
    Analyzed(Vec<PitchSample>),
    /// A device was unplugged. Its players are silent until it is back.
    DeviceLost(String),
    /// It is back, or there for the first time, and its players are heard.
    DeviceBack(String),
}

/// The microphones of a song or of the settings page: one stream per device, whose channels go to the players' chains
/// (two players share a SingStar dongle), and a thread that reads the pitch. Dropping it closes everything.
///
/// A device that goes away (a wireless receiver drops out for seconds) leaves its players' chains in place, silent. When
/// it is back they go on with the same gain, gate and monitor, and the other microphones never stop.
pub struct MicEngine {
    /// Before `devices`: they stop first.
    workers: Option<[Worker; 2]>,
    devices: Arc<Vec<Device>>,
    inputs: Vec<Arc<MicInput>>,
    not_responding: Vec<i32>,
    pace: Arc<Mutex<MicPace>>,
}

struct Device {
    id: String,
    inputs: Vec<Arc<MicInput>>,
    /// Its stream delivers.
    is_heard: AtomicBool,
    /// It comes through the sound server.
    is_shared: AtomicBool,
    /// Locked for a moment only, never while a driver is asked for something.
    line: Mutex<Option<Box<dyn AudioLine>>>,
    /// Callbacks at the last look, and how many looks ago there was a new one.
    callbacks: AtomicU64,
    still_for: AtomicU32,
}

impl Device {
    fn new(id: String, inputs: Vec<Arc<MicInput>>, line: Option<Box<dyn AudioLine>>) -> Self {
        let is_heard = AtomicBool::new(line.is_some());
        Self {
            id,
            inputs,
            is_heard,
            is_shared: AtomicBool::new(false),
            line: Mutex::new(line),
            callbacks: AtomicU64::new(0),
            still_for: AtomicU32::new(0),
        }
    }

    /// The sound server had it and gave it up: its stream is silent for good.
    fn is_shared_no_more(&self, backend: &dyn AudioBackend) -> bool {
        let is_shared = matches!(backend.input_access(&self.id), InputAccess::Shared { .. });
        self.is_shared.load(SeqCst) && !is_shared
    }

    fn opened(&self, backend: &dyn AudioBackend) {
        self.is_shared.store(matches!(backend.input_access(&self.id), InputAccess::Shared { .. }), SeqCst);
        self.callbacks.store(0, SeqCst);
    }

    /// It delivered once and stopped. A stream says nothing of it if the sound server took its microphone away.
    fn stands_still(&self) -> bool {
        let callbacks = self.line().as_ref().map_or(0, |line| line.stats().callbacks);
        if self.callbacks.swap(callbacks, SeqCst) != callbacks || callbacks == 0 {
            self.still_for.store(0, SeqCst);
            return false;
        }
        self.still_for.fetch_add(1, SeqCst) + 1 >= MicEngine::STILL_LOOKS
    }

    fn line(&self) -> MutexGuard<'_, Option<Box<dyn AudioLine>>> {
        self.line.lock().unwrap()
    }
}

impl MicEngine {
    /// How often a missing device is looked for.
    pub const LOOK_PERIOD: Duration = Duration::from_secs(1);
    /// A stream without a callback for so many looks is opened again.
    pub const STILL_LOOKS: u32 = 2;

    /// Opens what can be opened. A player whose mic is unplugged, or in use by another program, is silent until it can be
    /// had; one whose mic was never seen, refuses or does not answer is left out. `on_event` runs on the analysis thread; the engine may be dropped from
    /// inside it.
    pub fn start(backend: Arc<dyn AudioBackend>, slots: &[MicSlot], on_event: impl FnMut(MicEvent) + Send + 'static) -> Self {
        Self::start_with(backend, slots, Self::LOOK_PERIOD, on_event)
    }

    pub fn start_with(
        backend: Arc<dyn AudioBackend>,
        slots: &[MicSlot],
        look_period: Duration,
        on_event: impl FnMut(MicEvent) + Send + 'static,
    ) -> Self {
        let mut wanted: Vec<(String, Vec<MicPipeline>)> = vec![];
        for slot in slots {
            let Some(info) = backend.last_seen(&slot.mic.device_id).filter(|d| d.is_input()) else {
                log::warn!("Mic device missing and never seen: {}", slot.mic.device_id);
                continue;
            };
            let pipeline = MicPipeline::new(slot.player_id, slot.mic.channel, info.default_sample_rate_hz);
            pipeline.input().set_input_gain(slot.input_gain);
            pipeline.input().set_threshold(slot.threshold);
            if is_phone(&info.id) {
                pipeline.input().set_monitor_apart();
            }
            match wanted.iter_mut().find(|(id, _)| *id == info.id) {
                Some((_, pipelines)) => pipelines.push(pipeline),
                None => wanted.push((info.id, vec![pipeline])),
            }
        }

        let (mut devices, mut running, mut not_responding) = (vec![], vec![], vec![]);
        for (id, pipelines) in wanted {
            let inputs: Vec<Arc<MicInput>> = pipelines.iter().map(|p| p.input().clone()).collect();
            let line = if is_there(&*backend, &id) {
                match backend.open_input(&id, 2, input_callback(inputs.clone())) {
                    Ok(line) => {
                        line.set_monitor(monitor_callback(inputs.clone()));
                        Some(line)
                    }
                    Err(AudioError::NotResponding(_)) => {
                        not_responding.extend(inputs.iter().map(|i| i.player_id()));
                        continue;
                    }
                    Err(e) if is_in_use(&*backend, &id) => {
                        log::warn!("Mic device in use, waiting for it: {e}");
                        None
                    }
                    Err(e) => {
                        log::error!("Cannot open mic device {id}: {e}");
                        continue;
                    }
                }
            } else {
                log::warn!("Mic device not connected, waiting for it: {id}");
                None
            };
            let device = Device::new(id, inputs, line);
            device.opened(&*backend);
            devices.push(device);
            running.push(pipelines);
        }

        let inputs: Vec<_> = devices.iter().flat_map(|d| d.inputs.iter().cloned()).collect();
        let devices = Arc::new(devices);
        let pace = Arc::<Mutex<MicPace>>::default();
        let workers = (!devices.is_empty()).then(|| {
            log::info!("Mic engine started: {} players on {} devices", inputs.len(), devices.len());
            let (looked_at, looked_for) = (Arc::downgrade(&devices), Arc::downgrade(&devices));
            let analysis = Worker::start("mic analysis", ANALYZE_PERIOD, analysis(looked_at, running, pace.clone(), on_event));
            let reconnecting = Worker::start("mic devices", look_period, move || look(&looked_for, &*backend));
            [analysis, reconnecting]
        });
        Self { workers, devices, inputs, not_responding, pace }
    }

    /// At least one mic is open or waited for.
    pub fn is_running(&self) -> bool {
        self.workers.is_some()
    }

    /// The mics, also those that are silent because their device is away: for the monitor mix, the meters, and changing
    /// gain and gate while they run.
    pub fn inputs(&self) -> &[Arc<MicInput>] {
        &self.inputs
    }

    pub fn input(&self, player_id: i32) -> Option<&Arc<MicInput>> {
        self.inputs.iter().find(|i| i.player_id() == player_id)
    }

    /// Players whose device did not answer. It is there but did not start.
    pub fn not_responding(&self) -> &[i32] {
        &self.not_responding
    }

    /// A slot can still have a pipeline while its receiver is unplugged.
    pub fn is_open(&self, player_id: i32) -> bool {
        self.devices.iter().any(|d| d.is_heard.load(SeqCst) && d.inputs.iter().any(|i| i.player_id() == player_id))
    }

    /// Devices that are away or in use.
    pub fn waiting(&self) -> Vec<String> {
        self.devices.iter().filter(|d| !d.is_heard.load(SeqCst)).map(|d| d.id.clone()).collect()
    }

    /// Of the open streams, by device.
    pub fn stats(&self) -> Vec<(String, LineStats)> {
        self.devices.iter().filter_map(|d| Some((d.id.clone(), d.line().as_ref()?.stats()))).collect()
    }

    /// How steady all its streams and the analysis were until now.
    pub fn pace(&self) -> MicPace {
        *self.pace.lock().unwrap()
    }
}

impl Drop for MicEngine {
    fn drop(&mut self) {
        let MicPace { slips, slipped_ms, longest_gap_ms } = self.pace();
        if slips > 0 {
            log::warn!(
                "Microphones fell behind {slips} times, {slipped_ms:.0} ms in all; longest time between two analyses {longest_gap_ms:.0} ms"
            );
        }
    }
}

/// As far as the system can say; a device that is listed but gone does not open.
fn is_there(backend: &dyn AudioBackend, id: &str) -> bool {
    match backend.live_inputs() {
        Some(live) => live.iter().any(|d| d.id == id),
        None => backend.find(id).is_some(),
    }
}

fn is_in_use(backend: &dyn AudioBackend, id: &str) -> bool {
    matches!(backend.input_access(id), InputAccess::InUse { .. })
}

/// `devices` is held only for a moment: an engine dropped from an event closes its streams at once.
fn analysis(
    devices: Weak<Vec<Device>>,
    mut pipelines: Vec<Vec<MicPipeline>>,
    pace: Arc<Mutex<MicPace>>,
    mut on_event: impl FnMut(MicEvent) + Send + 'static,
) -> impl FnMut() + Send + 'static {
    let mut told: Vec<bool> =
        devices.upgrade().iter().flat_map(|d| d.iter().map(|d| d.is_heard.load(SeqCst)).collect::<Vec<_>>()).collect();
    let mut streams = vec![StreamPace::default(); pipelines.len()];
    let mut frames = vec![0; pipelines.len()];
    let mut analyzed_us: Option<f64> = None;
    let mut signals = BTreeMap::<i32, Signal>::new();
    move || {
        let now_us = clock::now_us();
        if let Some(before_us) = analyzed_us.replace(now_us) {
            pace.lock().unwrap().waited((now_us - before_us) / 1e3);
        }
        let Some(all) = devices.upgrade() else { return };
        let (mut samples, mut events) = (vec![], vec![]);
        let own = pipelines.iter_mut().zip(&mut told).zip(&mut streams).zip(&mut frames);
        for (device, (((pipelines, told), stream), frames)) in all.iter().zip(own) {
            if let Some(line) = &*device.line() {
                tell_first_block(&device.id, &line.stats(), frames);
                if !line.is_active() {
                    device.is_heard.store(false, SeqCst);
                }
                if let Some(ms) = stream.look(&line.stats(), line.sample_rate_hz()) {
                    pace.lock().unwrap().slipped(ms);
                }
            }
            let is_heard = device.is_heard.load(SeqCst);
            let first = samples.len();
            samples.extend(pipelines.iter_mut().map(|p| if is_heard { p.analyze() } else { p.silence() }));
            if is_heard && !is_phone(&device.id) {
                for sample in &samples[first..] {
                    signals.entry(sample.player_id).or_default().look(&device.id, sample, now_us);
                }
            }
            if is_heard != *told {
                *told = is_heard;
                let id = device.id.clone();
                log::info!("Mic device {}: {id}", if is_heard { "is back" } else { "is gone" });
                events.push(if is_heard { MicEvent::DeviceBack(id) } else { MicEvent::DeviceLost(id) });
            }
        }
        drop(all);
        events.push(MicEvent::Analyzed(samples));
        for event in events {
            // Not if the one before stopped the engine.
            if devices.strong_count() > 0 {
                on_event(event);
            }
        }
    }
}

/// What a microphone delivers, for the log: a receiver whose microphone is switched off may deliver nothing but zeros,
/// which a quiet room never does. Said when it has been so, or the other way, for [`SIGNAL_AFTER_US`].
#[derive(Default)]
struct Signal {
    is_zero: bool,
    since_us: Option<f64>,
    told: Option<bool>,
}

impl Signal {
    fn look(&mut self, id: &str, sample: &PitchSample, now_us: f64) {
        let is_zero = sample.level_rms == 0.0;
        if is_zero != self.is_zero || self.since_us.is_none() {
            (self.is_zero, self.since_us) = (is_zero, Some(now_us));
            return;
        }
        if self.told == Some(is_zero) || self.since_us.is_some_and(|since| now_us - since < SIGNAL_AFTER_US) {
            return;
        }
        self.told = Some(is_zero);
        let player = sample.player_id;
        if is_zero {
            log::info!("Mic {id}, microphone {player}: nothing but digital silence");
        } else {
            let db = 20.0 * (sample.level_rms / sample.input_gain.max(1e-6)).log10();
            log::info!("Mic {id}, microphone {player}: a signal, {db:.0} dB");
        }
    }
}

const SIGNAL_AFTER_US: f64 = 3e6;

/// Once for every stream: when its microphone began to deliver, to be held against the start of the song. `frames` is what
/// it had at the last look; fewer now: it is another stream.
fn tell_first_block(id: &str, stats: &LineStats, frames: &mut u64) {
    let is_new = *frames == 0 || stats.frames < *frames;
    *frames = stats.frames;
    if let Some(ms) = stats.first_block_ms.filter(|_| is_new) {
        log::info!("Mic delivers: {id}, first block {ms:.0} ms after its start, {:.0} ms ago", stats.ran_sec * 1e3);
    }
}

/// Closes what is gone and opens what is back. Both can take seconds in the driver.
fn look(devices: &Weak<Vec<Device>>, backend: &dyn AudioBackend) {
    let Some(count) = devices.upgrade().map(|devices| devices.len()) else { return };
    let live = backend.live_inputs();
    for n in 0..count {
        let Some(gone) = devices.upgrade().map(|devices| {
            let device = &devices[n];
            // The system sees an unplugged device before its stream ends.
            if live.as_ref().is_some_and(|live| live.iter().all(|d| d.id != device.id))
                || device.stands_still()
                || device.is_shared_no_more(backend)
            {
                device.is_heard.store(false, SeqCst);
            }
            if device.is_heard.load(SeqCst) { None } else { device.line().take() }
        }) else {
            return;
        };
        drop(gone);
    }

    let waits = |devices: Arc<Vec<Device>>| devices.iter().any(|d| d.line().is_none());
    if !devices.upgrade().is_some_and(waits) {
        return;
    }
    // Where the system cannot say what is there, the list can: but only once nothing is open any more.
    let Some(there) = live.or_else(|| backend.refresh_devices().then(|| backend.devices())) else { return };
    for n in 0..count {
        let Some((id, inputs)) = devices.upgrade().map(|devices| (devices[n].id.clone(), devices[n].inputs.clone())) else {
            return;
        };
        if devices.upgrade().is_none_or(|devices| devices[n].line().is_some())
            || there.iter().all(|d| d.id != id)
            || is_in_use(backend, &id)
        {
            continue;
        }
        match backend.open_input(&id, 2, input_callback(inputs.clone())) {
            Ok(line) => {
                line.set_monitor(monitor_callback(inputs));
                // Stopped meanwhile: the stream is closed again.
                let Some(devices) = devices.upgrade() else { return };
                *devices[n].line() = Some(line);
                devices[n].opened(backend);
                devices[n].is_heard.store(true, SeqCst);
            }
            Err(e) => log::warn!("Mic device {id} is back but does not open yet: {e}"),
        }
    }
}

/// The callback of one device: every player's channel out of the same block.
pub fn input_callback(inputs: Vec<Arc<MicInput>>) -> InputCallback {
    // Far above any driver's default block.
    let mut scratch = vec![0f32; 4096];
    Box::new(move |interleaved, _, channels, _| {
        for block in interleaved.chunks(scratch.len() * channels) {
            for input in &inputs {
                input.process(block, block.len() / channels, channels, &mut scratch);
            }
        }
    })
}

/// The same for the second stream of an input that has one for the speakers.
fn monitor_callback(inputs: Vec<Arc<MicInput>>) -> InputCallback {
    let mut scratch = vec![0f32; 4096];
    Box::new(move |mono, _, _, _| {
        for piece in mono.chunks(scratch.len()) {
            for input in &inputs {
                input.process_monitor(piece, &mut scratch);
            }
        }
    })
}
