//! Phones as an [`AudioBackend`]: the same [`MicEngine`](crate::mics::MicEngine) hears them as hears any microphone.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::thread;
use std::time::Duration;

use super::live::{Live, LiveStats};
use super::placer::{OUT_RATE, Placer, PlacerStats};
use super::protocol::{self, HEARD, IN_SONG, LISTEN, WEAK};
use super::{PREFIX, device_id};
use crate::{
    AudioBackend, AudioDevice, AudioError, AudioLine, BlockTime, InputCallback, LineStats, OutputCallback, OutputOptions, clock,
};

/// For so long after something loud it is still heard.
const HEARD_US: f64 = 600_000.0;
/// From singing to handing on, the same for every sample of the evening. It is all the time a block has for the Wi-Fi.
pub const DELAY_MS: f64 = 150.0;
/// Handed on at a time, as a driver would: 10 ms.
const FRAMES: usize = 480;
const PERIOD_US: f64 = FRAMES as f64 / OUT_RATE * 1e6;
/// For the speakers in smaller pieces, 5 ms: every piece waits in the mixer for its whole length.
const SPEAKER_FRAMES: usize = 240;
const SPEAKER_PERIOD_US: f64 = SPEAKER_FRAMES as f64 / OUT_RATE * 1e6;
/// So far behind, the speakers' way goes on from now: nothing is caught up there.
const BEHIND_US: f64 = 1e5;
/// A phone that sent nothing for so long is unplugged. Shorter than that is silence, and the stream goes on.
const GONE_US: f64 = 5e6;
/// A phone that is listened to and sent no sound for so long is said to be silent.
const QUIET_US: f64 = 1.5e6;
/// The log says so often what arrived, while a phone is listened to.
const TOLD_EVERY_US: f64 = 10e6;
/// The window over which a weak Wi-Fi is told, and the share of the sound that may miss in it.
const WINDOW_US: f64 = 3e6;
const WEAK_SHARE: f64 = 0.05;

/// The phones, by their ids. What a phone is told and what it sent is here; who it is, the caller knows.
#[derive(Default)]
pub struct PhoneBackend {
    phones: Mutex<BTreeMap<String, Arc<Phone>>>,
    /// Numbers the phones in the log, so that it needs no names.
    numbers: AtomicU32,
    changed: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

struct Phone {
    number: u32,
    rate: f64,
    placer: Mutex<Placer>,
    /// The core's clock at its last message.
    heard_us: AtomicU64,
    /// Its last block of sound, or when it was last asked to listen, whichever is later.
    sound_us: AtomicU64,
    open: Mutex<Option<Open>>,
    /// [`LISTEN`], [`IN_SONG`], [`HEARD`], as the app says.
    flags: AtomicU8,
    weak: AtomicBool,
    muted: AtomicBool,
    /// When it last sent something loud; 0: never.
    loud_us: AtomicU64,
    /// Whether it was there when last looked.
    was_there: AtomicBool,
}

struct Open {
    callback: InputCallback,
    /// On the core's clock, when the next block is handed on.
    due_us: f64,
    began_us: f64,
    stats: LineStats,
    speakers: Option<Speakers>,
}

/// The second stream of an open phone: what the speakers play.
struct Speakers {
    callback: InputCallback,
    due_us: f64,
    buffer: Live,
}

/// What one message of a phone did.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    /// The answers to its questions, then the state.
    pub answer: Vec<u8>,
    /// The first message of this phone, or the first after it was gone.
    pub is_back: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PhoneStats {
    pub number: u32,
    pub placer: PlacerStats,
    /// Of the speakers' way, while it is open.
    pub speakers: Option<LiveStats>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Phone {
    fn is_there(&self) -> bool {
        clock::now_us() - (self.heard_us.load(Relaxed) as f64) < GONE_US
    }

    fn state(&self) -> u8 {
        let flags = self.flags.load(Relaxed);
        let is_weak = flags & LISTEN != 0 && self.weak.load(Relaxed) && !self.muted.load(Relaxed);
        flags & (LISTEN | IN_SONG | HEARD) | if is_weak { WEAK } else { 0 }
    }
}

fn device(id: &str) -> AudioDevice {
    AudioDevice {
        id: device_id(id),
        // What a list would show; the app words a phone itself.
        name: "Phone".into(),
        max_input_channels: 1,
        max_output_channels: 0,
        default_sample_rate_hz: OUT_RATE,
        is_default_input: false,
        is_default_output: false,
    }
}

impl PhoneBackend {
    pub fn start() -> Arc<Self> {
        let backend = Arc::new(Self::default());
        let weak = Arc::downgrade(&backend);
        thread::Builder::new().name("phones".into()).spawn(move || hand_on(&weak)).expect("the system has a thread left");
        backend
    }

    /// Told when a phone comes or goes, on a thread of ours or of the caller of [`take`](Self::take). Set once.
    pub fn on_change(&self, changed: impl Fn() + Send + Sync + 'static) {
        drop(self.changed.set(Box::new(changed)));
    }

    fn say_changed(&self) {
        if let Some(changed) = self.changed.get() {
            changed();
        }
    }

    fn get(&self, id: &str) -> Option<Arc<Phone>> {
        lock(&self.phones).get(id).cloned()
    }

    fn all(&self) -> Vec<(String, Arc<Phone>)> {
        lock(&self.phones).iter().map(|(id, phone)| (id.clone(), phone.clone())).collect()
    }

    /// The records of one message of the phone `id`, which records at `rate`. `None`: not our records.
    pub fn take(&self, id: &str, rate: f64, bytes: &[u8]) -> Option<Taken> {
        let (phone, is_back) = {
            let mut phones = lock(&self.phones);
            let phone = match phones.get(id).filter(|phone| phone.rate == rate) {
                Some(phone) => phone.clone(),
                None => {
                    let number = phones.get(id).map_or_else(|| self.numbers.fetch_add(1, Relaxed) + 1, |old| old.number);
                    let phone = Arc::new(Phone {
                        number,
                        rate,
                        placer: Mutex::new(Placer::new(rate)),
                        heard_us: AtomicU64::new(0),
                        sound_us: AtomicU64::new(0),
                        open: Mutex::default(),
                        flags: AtomicU8::new(0),
                        weak: AtomicBool::new(false),
                        muted: AtomicBool::new(false),
                        loud_us: AtomicU64::new(0),
                        was_there: AtomicBool::new(false),
                    });
                    log::info!("Phone {number} sends at {rate} Hz");
                    phones.insert(id.to_owned(), phone.clone());
                    phone
                }
            };
            phone.heard_us.store(clock::now_us() as u64, Relaxed);
            let is_back = !phone.was_there.swap(true, Relaxed);
            (phone, is_back)
        };
        let now_ms = clock::now_us() / 1e3;
        let mut answer = vec![];
        let read = protocol::read(bytes, now_ms, &mut lock(&phone.placer), &mut answer)?;
        if read.blocks > 0 {
            phone.sound_us.store(clock::now_us() as u64, Relaxed);
        }
        if let Some(muted) = read.muted
            && phone.muted.swap(muted, Relaxed) != muted
        {
            log::info!("Phone {} {}", phone.number, if muted { "muted" } else { "sings on" });
        }
        if read.loud {
            phone.loud_us.store(clock::now_us() as u64, Relaxed);
        }
        answer.extend(protocol::state(phone.state()));
        if is_back {
            log::info!("Phone {} is there", phone.number);
            self.say_changed();
        }
        Some(Taken { answer, is_back })
    }

    /// Whether it sends blocks (`listen`), its person's song is on, and a voice is heard from it.
    pub fn tell(&self, id: &str, listen: bool, in_song: bool, heard: bool) {
        if let Some(phone) = self.get(id) {
            let flags = if listen { LISTEN } else { 0 } | if in_song { IN_SONG } else { 0 } | if heard { HEARD } else { 0 };
            if phone.flags.swap(flags, Relaxed) & LISTEN == 0 && listen {
                phone.sound_us.store(clock::now_us() as u64, Relaxed);
            }
        }
    }

    /// The state record's flags as they are now, for a socket that says when they change.
    pub fn state_of(&self, id: &str) -> Option<u8> {
        self.get(id).map(|phone| phone.state())
    }

    /// Whether something loud came from it a moment ago: what the page's own try shows, outside any song.
    pub fn hears(&self, id: &str) -> bool {
        self.get(id).is_some_and(|phone| {
            let loud_us = phone.loud_us.load(Relaxed) as f64;
            loud_us > 0.0 && clock::now_us() - loud_us < HEARD_US
        })
    }

    /// The ids of the phones that send now.
    pub fn there(&self) -> Vec<String> {
        self.all().into_iter().filter(|(_, phone)| phone.is_there()).map(|(id, _)| id).collect()
    }

    /// It is no microphone any more.
    pub fn forget(&self, id: &str) {
        let gone = lock(&self.phones).remove(id);
        if let Some(phone) = gone {
            log::info!("Phone {} is no microphone any more", phone.number);
            self.say_changed();
        }
    }

    pub fn stats(&self, id: &str) -> Option<PhoneStats> {
        self.get(id).map(|phone| {
            let speakers = lock(&phone.open).as_ref().and_then(|open| open.speakers.as_ref().map(|s| s.buffer.stats()));
            PhoneStats { number: phone.number, placer: lock(&phone.placer).stats, speakers }
        })
    }
}

/// What the log and the weak Wi-Fi flag were last reckoned from.
#[derive(Default)]
struct Told {
    at_us: f64,
    log: PlacerStats,
    window_us: f64,
    window: PlacerStats,
}

/// One thread for all phones. It takes locks, unlike a driver's callback: the network side holds them for microseconds, and
/// a block that is handed on a moment later is still the same block.
fn hand_on(backend: &Weak<PhoneBackend>) {
    let mut block = [0f32; FRAMES];
    let mut piece = [0f32; SPEAKER_FRAMES];
    let mut told: BTreeMap<u32, Told> = BTreeMap::new();
    while let Some(backend) = backend.upgrade() {
        let mut is_changed = false;
        for (_, phone) in backend.all() {
            let is_there = phone.is_there();
            if !is_there && phone.was_there.swap(false, Relaxed) {
                log::info!("Phone {} sends nothing any more", phone.number);
                is_changed = true;
            }
            if let Some(open) = lock(&phone.open).as_mut() {
                while open.due_us <= clock::now_us() {
                    let started_us = clock::now_us();
                    // The newest sample of a block that is handed on now is `DELAY_MS` old.
                    let sung_us = open.due_us - DELAY_MS * 1e3 - PERIOD_US;
                    lock(&phone.placer).render(sung_us / 1e3, &mut block);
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
                if let Some(speakers) = &mut open.speakers {
                    let flags = phone.flags.load(Relaxed);
                    let audible = is_there && flags & LISTEN != 0 && !phone.muted.load(Relaxed);
                    let now_us = clock::now_us();
                    if now_us - speakers.due_us > BEHIND_US {
                        speakers.due_us = now_us;
                    }
                    while speakers.due_us <= now_us {
                        speakers.buffer.render(&lock(&phone.placer), now_us / 1e3, audible, &mut piece);
                        (speakers.callback)(&piece, SPEAKER_FRAMES, 1, &BlockTime { at_us: speakers.due_us });
                        speakers.due_us += SPEAKER_PERIOD_US;
                    }
                }
            }
            reckon(&phone, told.entry(phone.number).or_default());
        }
        if is_changed {
            backend.say_changed();
        }
        drop(backend);
        thread::sleep(Duration::from_millis(2));
    }
}

/// Only what arrived while the phone was asked to send counts: else it sends nothing on purpose.
fn reckon(phone: &Phone, told: &mut Told) {
    let now_us = clock::now_us();
    let is_listened = phone.flags.load(Relaxed) & LISTEN != 0 && !phone.muted.load(Relaxed) && lock(&phone.open).is_some();
    if !is_listened {
        *told = Told::default();
        phone.weak.store(false, Relaxed);
        return;
    }
    if now_us - told.window_us < WINDOW_US && told.at_us > 0.0 && now_us - told.at_us < TOLD_EVERY_US {
        return;
    }
    let stats = lock(&phone.placer).stats;
    let share = |of: &PlacerStats| {
        let out = stats.out_frames.saturating_sub(of.out_frames);
        if out == 0 { 0.0 } else { stats.missing_frames.saturating_sub(of.missing_frames) as f64 / out as f64 }
    };
    if told.at_us == 0.0 {
        // The first moments of listening have nothing to hand on yet: they count for nothing.
        *told = Told { at_us: now_us, log: stats, window_us: now_us, window: stats };
        return;
    }
    if now_us - told.window_us >= WINDOW_US {
        phone.weak.store(share(&told.window) > WEAK_SHARE, Relaxed);
        (told.window_us, told.window) = (now_us, stats);
    }
    if now_us - told.at_us >= TOLD_EVERY_US {
        log::info!(
            "Phone {}: {} blocks, {} late, {:.1} % missing, {} jumps, {} stops, round trip {:.0} ms",
            phone.number,
            stats.blocks.saturating_sub(told.log.blocks),
            stats.late_blocks.saturating_sub(told.log.late_blocks),
            share(&told.log) * 100.0,
            stats.jumps.saturating_sub(told.log.jumps),
            stats.steps.saturating_sub(told.log.steps),
            stats.round_trip_ms,
        );
        if let Some(speakers) = lock(&phone.open).as_ref().and_then(|open| open.speakers.as_ref().map(|s| s.buffer.stats())) {
            log::info!(
                "Phone {} to the speakers: {:.0} ms after it was sung, at least {:.0} ms in hand, {} gaps, {} skips",
                phone.number,
                speakers.age_ms,
                speakers.floor_ms,
                speakers.gaps,
                speakers.skips,
            );
        }
        (told.at_us, told.log) = (now_us, stats);
    }
}

struct Line {
    phone: Arc<Phone>,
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
        DELAY_MS / 1e3
    }

    fn stats(&self) -> LineStats {
        lock(&self.phone.open).as_ref().map(|open| open.stats).unwrap_or_default()
    }

    fn set_monitor(&self, callback: InputCallback) -> bool {
        let mut open = lock(&self.phone.open);
        let Some(open) = open.as_mut() else { return false };
        open.speakers = Some(Speakers { callback, due_us: clock::now_us(), buffer: Live::default() });
        true
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        lock(&self.phone.open).take();
    }
}

impl PhoneBackend {
    fn there_as_device(&self, device: &str) -> Option<(String, Arc<Phone>)> {
        let id = device.strip_prefix(PREFIX)?;
        Some((id.to_owned(), self.get(id).filter(|phone| phone.is_there())?))
    }
}

impl AudioBackend for PhoneBackend {
    fn devices(&self) -> Vec<AudioDevice> {
        self.there().iter().map(|id| device(id)).collect()
    }

    fn refresh_devices(&self) -> bool {
        true
    }

    fn is_silent(&self, device_id: &str) -> bool {
        let Some(id) = device_id.strip_prefix(PREFIX) else { return false };
        self.get(id).is_none_or(|phone| {
            // The core's clock starts near 0, so "never" cannot be told by the time passed
            let sound = phone.sound_us.load(Relaxed);
            phone.muted.load(Relaxed) || sound == 0 || clock::now_us() - sound as f64 > QUIET_US
        })
    }

    fn find(&self, device_id: &str) -> Option<AudioDevice> {
        self.there_as_device(device_id).map(|(id, _)| device(&id))
    }

    fn live_inputs(&self) -> Option<Vec<AudioDevice>> {
        Some(self.devices())
    }

    /// Also one that is gone: its place keeps its name.
    fn last_seen(&self, device_id: &str) -> Option<AudioDevice> {
        device_id.strip_prefix(PREFIX).map(device)
    }

    fn later_ms(&self, _: &str) -> f64 {
        DELAY_MS
    }

    fn sink_output_id(&self, _: &str) -> Option<String> {
        None
    }

    fn open_input(&self, device_id: &str, _: usize, callback: InputCallback) -> Result<Box<dyn AudioLine>, AudioError> {
        let (_, phone) = self.there_as_device(device_id).ok_or_else(|| AudioError::missing(device_id))?;
        let mut open = lock(&phone.open);
        if open.is_some() {
            return Err(AudioError::Failed(format!("{device_id}: open already")));
        }
        let began_us = clock::now_us();
        *open = Some(Open { callback, due_us: began_us, began_us, stats: LineStats::default(), speakers: None });
        drop(open);
        Ok(Box::new(Line { phone }))
    }

    fn open_output(&self, device_id: &str, _: OutputOptions, _: OutputCallback) -> Result<Box<dyn AudioLine>, AudioError> {
        Err(AudioError::Failed(format!("{device_id}: a phone is no output")))
    }
}
