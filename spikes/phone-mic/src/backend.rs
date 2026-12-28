//! Phones as an `AudioBackend`: the same `MicEngine` hears them as hears PortAudio's microphones.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread;
use std::time::Duration;

use uk_audio::{
    AudioBackend, AudioDevice, AudioError, AudioLine, BlockTime, InputCallback, LineStats, OutputCallback, OutputOptions, clock,
};

use crate::placer::{OUT_RATE, Placer, PlacerStats};

/// Handed on at a time, as a driver would: 10 ms.
pub const FRAMES: usize = 480;
const PERIOD_US: f64 = FRAMES as f64 / OUT_RATE * 1e6;
/// A phone that sent nothing for so long is unplugged. Shorter than that is silence, and the stream goes on.
const GONE_US: f64 = 5e6;

pub struct Phone {
    pub id: String,
    pub placer: Mutex<Placer>,
    /// The core's clock at its last message.
    heard_us: AtomicU64,
    open: Mutex<Option<Open>>,
    /// What the page says about itself, as it is.
    pub says: Mutex<serde_json::Value>,
}

struct Open {
    callback: InputCallback,
    /// On the core's clock, when the next block is handed on.
    due_us: f64,
    began_us: f64,
    stats: LineStats,
}

impl Phone {
    pub fn heard(&self) {
        self.heard_us.store(clock::now_us() as u64, Relaxed);
    }

    fn is_there(&self) -> bool {
        clock::now_us() - (self.heard_us.load(Relaxed) as f64) < GONE_US
    }

    pub fn placer(&self) -> MutexGuard<'_, Placer> {
        self.placer.lock().unwrap()
    }

    pub fn stats(&self) -> PlacerStats {
        self.placer().stats
    }

    fn device(&self) -> AudioDevice {
        AudioDevice {
            id: self.id.clone(),
            name: self.id.clone(),
            max_input_channels: 1,
            max_output_channels: 0,
            default_sample_rate_hz: OUT_RATE,
            is_default_input: false,
            is_default_output: false,
        }
    }
}

/// `delay_ms`: from singing to handing on, the same for every sample of the evening. It is all the time a block has for the
/// Wi-Fi, and what the calibration would measure on top of the phone's own delay.
pub struct PhoneBackend {
    pub delay_ms: f64,
    phones: Mutex<BTreeMap<String, Arc<Phone>>>,
}

impl PhoneBackend {
    pub fn start(delay_ms: f64) -> Arc<Self> {
        let backend = Arc::new(Self { delay_ms, phones: Mutex::default() });
        let weak = Arc::downgrade(&backend);
        thread::Builder::new().name("phones".into()).spawn(move || hand_on(&weak)).expect("the system has a thread left");
        backend
    }

    /// The phone of this name, new or known. `rate`: of its recording; another one than before begins anew.
    pub fn phone(&self, id: &str, rate: f64) -> Arc<Phone> {
        let mut phones = self.phones.lock().unwrap();
        let phone = phones.entry(id.to_owned()).or_insert_with(|| {
            Arc::new(Phone {
                id: id.to_owned(),
                placer: Mutex::new(Placer::new(rate)),
                heard_us: AtomicU64::new(0),
                open: Mutex::default(),
                says: Mutex::default(),
            })
        });
        phone.heard();
        phone.clone()
    }

    pub fn known(&self, id: &str) -> Option<Arc<Phone>> {
        self.phones.lock().unwrap().get(id).cloned()
    }

    fn all(&self) -> Vec<Arc<Phone>> {
        self.phones.lock().unwrap().values().cloned().collect()
    }
}

/// One thread for all phones. It takes locks, unlike a driver's callback: the network side holds them for microseconds, and
/// a block that is handed on a moment later is still the same block.
fn hand_on(backend: &Weak<PhoneBackend>) {
    let mut block = [0f32; FRAMES];
    while let Some(backend) = backend.upgrade() {
        for phone in backend.all() {
            let mut open = phone.open.lock().unwrap();
            let Some(open) = open.as_mut() else { continue };
            while open.due_us <= clock::now_us() {
                let started_us = clock::now_us();
                // The newest sample of a block that is handed on now is `delay_ms` old.
                let sung_us = open.due_us - backend.delay_ms * 1e3 - PERIOD_US;
                phone.placer().render(sung_us / 1e3, &mut block);
                (open.callback)(&block, FRAMES, 1, &BlockTime { at_us: sung_us });
                open.due_us += PERIOD_US;
                let (stats, now_us) = (&mut open.stats, clock::now_us());
                stats.callbacks += 1;
                stats.frames += FRAMES as u64;
                stats.largest_block = FRAMES;
                stats.ran_sec = (now_us - open.began_us) / 1e6;
                stats.first_block_ms.get_or_insert(stats.ran_sec * 1e3);
                stats.longest_ms = stats.longest_ms.max((now_us - started_us) / 1e3);
            }
        }
        drop(backend);
        thread::sleep(Duration::from_millis(5));
    }
}

struct Line {
    phone: Arc<Phone>,
    delay_ms: f64,
}

impl AudioLine for Line {
    fn is_active(&self) -> bool {
        self.phone.is_there()
    }

    fn sample_rate_hz(&self) -> f64 {
        OUT_RATE
    }

    fn channels(&self) -> usize {
        1
    }

    fn latency_sec(&self) -> f64 {
        self.delay_ms / 1e3
    }

    fn stats(&self) -> LineStats {
        self.phone.open.lock().unwrap().as_ref().map(|open| open.stats).unwrap_or_default()
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        self.phone.open.lock().unwrap().take();
    }
}

impl AudioBackend for PhoneBackend {
    fn devices(&self) -> Vec<AudioDevice> {
        self.all().iter().filter(|p| p.is_there()).map(|p| p.device()).collect()
    }

    fn refresh_devices(&self) -> bool {
        true
    }

    fn find(&self, device_id: &str) -> Option<AudioDevice> {
        self.known(device_id).filter(|p| p.is_there()).map(|p| p.device())
    }

    fn live_inputs(&self) -> Option<Vec<AudioDevice>> {
        Some(self.devices())
    }

    fn last_seen(&self, device_id: &str) -> Option<AudioDevice> {
        self.known(device_id).map(|p| p.device())
    }

    fn sink_output_id(&self, _: &str) -> Option<String> {
        None
    }

    fn open_input(&self, device_id: &str, _: usize, callback: InputCallback) -> Result<Box<dyn AudioLine>, AudioError> {
        let failed = |why: &str| AudioError::Failed(format!("{device_id}: {why}"));
        let phone = self.known(device_id).ok_or_else(|| failed("no such phone"))?;
        let mut open = phone.open.lock().unwrap();
        if open.is_some() {
            return Err(failed("open already"));
        }
        let began_us = clock::now_us();
        *open = Some(Open { callback, due_us: began_us, began_us, stats: LineStats::default() });
        drop(open);
        Ok(Box::new(Line { phone, delay_ms: self.delay_ms }))
    }

    fn open_output(&self, device_id: &str, _: OutputOptions, _: OutputCallback) -> Result<Box<dyn AudioLine>, AudioError> {
        Err(AudioError::Failed(format!("{device_id}: a phone is no output")))
    }
}
