//! A room without devices: outputs and microphones that run in real time, and microphones that hear the speakers.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use uk_app::ports::{Channel, Speaker, Speakers};
use uk_audio::clock::now_us;
use uk_audio::{
    AudioBackend, AudioDevice, AudioError, AudioLine, BlockTime, InputAccess, InputCallback, LineStats, OutputCallback,
    OutputOptions,
};
use uk_core::timing::OutputKind;
use uk_store::documents::ChannelOutput;

pub const RATE: f64 = 48000.0;
pub const BLOCK: usize = 480;
/// How far ahead an output is filled.
pub const BUFFER_US: f64 = 20_000.0;

pub fn mic(id: &str, channels: usize) -> AudioDevice {
    // Linux: only sound cards are offered, which ALSA names like this.
    AudioDevice { name: format!("{id} (hw:1,0)"), ..device(id, channels, 0) }
}

pub fn speaker(id: &str) -> AudioDevice {
    device(id, 0, 2)
}

fn device(id: &str, inputs: usize, outputs: usize) -> AudioDevice {
    AudioDevice {
        id: id.into(),
        name: id.into(),
        max_input_channels: inputs,
        max_output_channels: outputs,
        default_sample_rate_hz: RATE,
        is_default_input: false,
        is_default_output: false,
    }
}

/// What is sung into a microphone, at a moment of the clock in seconds.
type Sings = Box<dyn Fn(f64) -> f32 + Send>;

#[derive(Default)]
struct State {
    devices: Vec<AudioDevice>,
    unplugged: Vec<AudioDevice>,
    /// Other names of devices.
    aliases: HashMap<String, String>,
    silent: HashSet<String>,
    access: HashMap<String, InputAccess>,
    lines: Vec<Line>,
    sings: HashMap<String, Sings>,
    /// The last second of what the speakers played: when each sample is heard, and the sample.
    played: VecDeque<(f64, f32)>,
    /// What the microphones hear of the speakers, this much later.
    echo_us: Option<f64>,
}

struct Line {
    id: String,
    active: Arc<AtomicBool>,
    open: Weak<()>,
    callback: Callback,
}

enum Callback {
    In(usize, InputCallback),
    Out(usize, OutputCallback),
}

pub struct Room(Arc<Mutex<State>>);

impl Room {
    pub fn with(devices: Vec<AudioDevice>) -> Arc<Self> {
        let state = Arc::new(Mutex::new(State { devices, ..State::default() }));
        let room = Arc::downgrade(&state);
        thread::spawn(move || {
            // As a device does it: what it says of the time is right, also when this thread is late.
            let mut due_us = now_us();
            while let Some(room) = room.upgrade() {
                room.lock().unwrap().block(due_us);
                drop(room);
                due_us += BLOCK as f64 / RATE * 1e6;
                thread::sleep(Duration::from_secs_f64((due_us - now_us()).max(0.0) / 1e6));
            }
        });
        Arc::new(Self(state))
    }

    pub fn also_called(&self, id: &str, other: &str) {
        self.0.lock().unwrap().aliases.insert(other.into(), id.into());
    }

    pub fn does_not_answer(&self, id: &str) {
        self.0.lock().unwrap().silent.insert(id.into());
    }

    pub fn is_had(&self, id: &str, access: InputAccess) {
        self.0.lock().unwrap().access.insert(id.into(), access);
    }

    pub fn sing(&self, id: &str, sings: impl Fn(f64) -> f32 + Send + 'static) {
        self.0.lock().unwrap().sings.insert(id.into(), Box::new(sings));
    }

    pub fn microphones_hear_the_speakers_after(&self, ms: f64) {
        self.0.lock().unwrap().echo_us = Some(ms * 1e3);
    }

    pub fn plug_in(&self, device: AudioDevice) {
        self.0.lock().unwrap().devices.push(device);
    }

    pub fn unplug(&self, id: &str) {
        let mut state = self.0.lock().unwrap();
        let (gone, there) = state.devices.drain(..).partition(|d| d.id == id);
        state.devices = there;
        state.unplugged.extend::<Vec<_>>(gone);
        state.lines.iter().filter(|l| l.id == id).for_each(|l| l.active.store(false, SeqCst));
    }

    pub fn plug_in_again(&self, id: &str) {
        let mut state = self.0.lock().unwrap();
        let at = state.unplugged.iter().position(|d| d.id == id).expect("it was unplugged");
        let device = state.unplugged.remove(at);
        state.devices.push(device);
    }

    /// Ids of the open streams.
    pub fn open(&self) -> Vec<String> {
        let state = self.0.lock().unwrap();
        let mut ids: Vec<String> = state.lines.iter().filter(|l| l.open.strong_count() > 0).map(|l| l.id.clone()).collect();
        ids.sort();
        ids
    }

    /// The loudest sample the speakers played in the last `ms`.
    pub fn loudness(&self, ms: u64) -> f32 {
        let since = now_us() - ms as f64 * 1e3;
        self.0.lock().unwrap().played.iter().filter(|(at, _)| *at >= since).fold(0f32, |max, (_, s)| max.max(s.abs()))
    }
}

impl State {
    fn block(&mut self, now: f64) {
        self.lines.retain(|l| l.open.strong_count() > 0);
        let mut mixed = vec![0f32; BLOCK];
        let mut played = false;
        for line in self.lines.iter_mut().filter(|l| l.active.load(SeqCst)) {
            if let Callback::Out(channels, callback) = &mut line.callback {
                let mut out = vec![0f32; BLOCK * *channels];
                callback(&mut out, BLOCK, *channels, &BlockTime { at_us: now + BUFFER_US });
                mixed.iter_mut().zip(out.chunks(*channels)).for_each(|(m, frame)| *m += frame[0]);
                played = true;
            }
        }
        if played {
            let at = |i: usize| now + BUFFER_US + i as f64 / RATE * 1e6;
            self.played.extend(mixed.iter().enumerate().map(|(i, s)| (at(i), *s)));
        }
        while self.played.front().is_some_and(|(at, _)| *at < now - 1e6) {
            self.played.pop_front();
        }
        let began = now - BLOCK as f64 / RATE * 1e6;
        for line in self.lines.iter_mut().filter(|l| l.active.load(SeqCst)) {
            let Callback::In(channels, callback) = &mut line.callback else {
                continue;
            };
            let sings = self.sings.get(&line.id);
            let mut heard: Vec<f32> = (0..BLOCK).map(|i| sings.map_or(0.0, |s| s(began / 1e6 + i as f64 / RATE))).collect();
            if let Some(echo_us) = self.echo_us {
                let from = began - echo_us;
                let first = self.played.partition_point(|(at, _)| *at < from);
                if self.played.get(first).is_some_and(|(at, _)| at - from < 1e4) {
                    heard.iter_mut().zip(self.played.range(first..)).for_each(|(h, (_, s))| *h += s * 0.5);
                }
            }
            let interleaved: Vec<f32> = heard.iter().flat_map(|s| vec![*s; *channels]).collect();
            callback(&interleaved, BLOCK, *channels, &BlockTime { at_us: began });
        }
    }
}

impl Room {
    fn line(&self, id: &str, channels: usize, callback: Callback) -> Result<Box<dyn AudioLine>, AudioError> {
        let mut state = self.0.lock().unwrap();
        if state.silent.contains(id) {
            return Err(AudioError::NotResponding(id.into()));
        }
        if matches!(state.access.get(id), Some(InputAccess::InUse { .. })) {
            return Err(AudioError::Failed(id.into()));
        }
        let (active, open) = (Arc::new(AtomicBool::new(true)), Arc::new(()));
        state.lines.push(Line { id: id.into(), active: active.clone(), open: Arc::downgrade(&open), callback });
        Ok(Box::new(OpenLine { channels, active, _open: open }))
    }
}

impl AudioBackend for Room {
    fn devices(&self) -> Vec<AudioDevice> {
        self.0.lock().unwrap().devices.clone()
    }

    fn refresh_devices(&self) -> bool {
        self.open().is_empty()
    }

    fn find(&self, device_id: &str) -> Option<AudioDevice> {
        let state = self.0.lock().unwrap();
        let id = state.aliases.get(device_id).map_or(device_id, String::as_str);
        state.devices.iter().find(|d| d.id == id).cloned()
    }

    /// As Linux does.
    fn live_inputs(&self) -> Option<Vec<AudioDevice>> {
        Some(self.devices().into_iter().filter(AudioDevice::is_input).collect())
    }

    fn last_seen(&self, device_id: &str) -> Option<AudioDevice> {
        self.find(device_id).or_else(|| self.0.lock().unwrap().unplugged.iter().find(|d| d.id == device_id).cloned())
    }

    fn input_access(&self, device_id: &str) -> InputAccess {
        self.0.lock().unwrap().access.get(device_id).cloned().unwrap_or_default()
    }

    fn sink_output_id(&self, _: &str) -> Option<String> {
        None
    }

    fn open_input(&self, id: &str, channels: usize, callback: InputCallback) -> Result<Box<dyn AudioLine>, AudioError> {
        self.line(id, channels, Callback::In(channels, callback))
    }

    fn open_output(&self, id: &str, options: OutputOptions, callback: OutputCallback) -> Result<Box<dyn AudioLine>, AudioError> {
        let channels = options.channel_offset + 2;
        self.line(id, channels, Callback::Out(channels, callback))
    }
}

struct OpenLine {
    channels: usize,
    active: Arc<AtomicBool>,
    _open: Arc<()>,
}

impl AudioLine for OpenLine {
    fn is_active(&self) -> bool {
        self.active.load(SeqCst)
    }
    fn sample_rate_hz(&self) -> f64 {
        RATE
    }
    fn channels(&self) -> usize {
        self.channels
    }
    fn latency_sec(&self) -> f64 {
        0.0
    }
    fn stats(&self) -> LineStats {
        LineStats::default()
    }
}

/// libmpv's side of the speakers.
#[derive(Default)]
pub struct Boxes {
    pub there: Mutex<Vec<Speaker>>,
    pub default: Mutex<Option<String>>,
    pub routed: Mutex<Vec<(Channel, ChannelOutput)>>,
}

pub fn a_box(name: &str) -> Speaker {
    Speaker { id: format!("pipewire/{name}"), name: name.into(), kind: OutputKind::Other, sink: Some(name.into()) }
}

impl Boxes {
    pub fn with(names: &[&str]) -> Arc<Self> {
        let default = names.first().map(|name| format!("pipewire/{name}"));
        let there = names.iter().map(|name| a_box(name)).collect();
        Arc::new(Self { there: Mutex::new(there), default: Mutex::new(default), routed: Mutex::default() })
    }

    /// Where a channel plays now.
    pub fn plays(&self, channel: Channel) -> Option<ChannelOutput> {
        self.routed.lock().unwrap().iter().rev().find(|(c, _)| *c == channel).map(|(_, output)| output.clone())
    }
}

impl Speakers for Boxes {
    fn list(&self) -> Option<Vec<Speaker>> {
        Some(self.there.lock().unwrap().clone())
    }

    fn system_default(&self) -> Option<String> {
        self.default.lock().unwrap().clone()
    }

    fn route(&self, channel: Channel, output: &ChannelOutput) {
        self.routed.lock().unwrap().push((channel, output.clone()));
    }
}

/// Waits for what another thread does.
pub fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !is_so() {
        assert!(Instant::now() < end, "never: {what}");
        thread::sleep(Duration::from_millis(5));
    }
}
