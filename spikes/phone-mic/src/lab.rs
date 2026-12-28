//! What the measurements need: a song made in code, what a browser is started with, and the judge.

use std::f64::consts::TAU;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use uk_audio::mics::{MicPipeline, input_callback};
use uk_audio::{AudioBackend, AudioDevice, AudioError, AudioLine, BlockTime, InputCallback, OutputCallback, OutputOptions};
use uk_core::players::MicChannelSide;

use crate::backend::PhoneBackend;
use crate::random::Random;

pub const RATE: usize = 48_000;

/// A voice-like tone (six harmonics, vibrato) on changing notes with pauses, a click at the start of every pause, and
/// quiet noise under all of it, so that every 20 ms of it are like no other.
pub fn song(seconds: usize, seed: u64) -> Vec<f32> {
    let mut random = Random(seed);
    let mut samples = Vec::with_capacity(seconds * RATE);
    let mut phase = 0.0f64;
    // Not white, so that it stays like itself when it is moved by a part of a sample.
    let mut last = [0.0; 4];
    let mut noise = move |random: &mut Random| {
        last.rotate_left(1);
        last[3] = random.between(-0.004, 0.004);
        last.iter().sum::<f64>() / 4.0
    };
    while samples.len() < seconds * RATE {
        let hz = 440.0 * 2f64.powf((random.between(48.0, 76.0).round() - 69.0) / 12.0);
        let (sung, still) = (random.between(0.25, 0.7), random.between(0.06, 0.25));
        let length = (sung * RATE as f64) as usize;
        for n in 0..length {
            let t = n as f64 / RATE as f64;
            phase += hz * (1.0 + 0.01 * (TAU * 5.5 * t).sin()) / RATE as f64;
            let edge = (n.min(length - n) as f64 / 480.0).min(1.0);
            let tone: f64 = (1..=6).map(|h| (TAU * phase * f64::from(h)).sin() / f64::from(h)).sum();
            samples.push((0.2 * edge * tone + noise(&mut random)) as f32);
        }
        for n in 0..(still * RATE as f64) as usize {
            let loud = if n < 96 { 175.0 } else { 1.0 };
            samples.push((loud * noise(&mut random)) as f32);
        }
    }
    samples.truncate(seconds * RATE);
    samples
}

pub fn write_wav(path: &Path, samples: &[f32]) -> io::Result<()> {
    let size = samples.len() as u32 * 2;
    let mut bytes = Vec::with_capacity(size as usize + 44);
    bytes.extend(b"RIFF");
    bytes.extend((size + 36).to_le_bytes());
    bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    bytes.extend((RATE as u32).to_le_bytes());
    bytes.extend((RATE as u32 * 2).to_le_bytes());
    bytes.extend(b"\x02\0\x10\0data");
    bytes.extend(size.to_le_bytes());
    bytes.extend(samples.iter().flat_map(|s| ((s * 32767.0).round() as i16).to_le_bytes()));
    fs::write(path, bytes)
}

/// A browser without a window whose microphone is the file, played once. It ends when this is dropped.
pub struct Browser(Child);

impl Browser {
    pub fn open(chromium: &str, profile: &Path, wav: &Path, address: &str) -> io::Result<Self> {
        let child = Command::new(chromium)
            .args(["--no-sandbox", "--disable-gpu", "--ignore-certificate-errors", "--no-first-run"])
            .args(["--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream"])
            .arg("--autoplay-policy=no-user-gesture-required")
            .arg(format!("--use-file-for-fake-audio-capture={}%noloop", wav.display()))
            .arg(format!("--user-data-dir={}", profile.display()))
            .args(["--remote-debugging-port=0", address])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self(child))
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// What a phone's `InputCallback` was given: every sample, and the time of the first.
#[derive(Default)]
pub struct Tape {
    pub samples: Vec<f32>,
    pub began_us: Option<f64>,
    /// Largest step between two blocks' times that is not their length, µs.
    pub uneven_us: f64,
}

pub type Tapes = Arc<Mutex<Vec<(String, Arc<Mutex<Tape>>)>>>;

/// The phones, with a tape on the way to whoever opens them.
pub struct Taped {
    pub phones: Arc<PhoneBackend>,
    pub tapes: Tapes,
    pub seconds: usize,
}

impl AudioBackend for Taped {
    fn devices(&self) -> Vec<AudioDevice> {
        self.phones.devices()
    }

    fn refresh_devices(&self) -> bool {
        self.phones.refresh_devices()
    }

    fn find(&self, device_id: &str) -> Option<AudioDevice> {
        self.phones.find(device_id)
    }

    fn live_inputs(&self) -> Option<Vec<AudioDevice>> {
        self.phones.live_inputs()
    }

    fn last_seen(&self, device_id: &str) -> Option<AudioDevice> {
        self.phones.last_seen(device_id)
    }

    fn sink_output_id(&self, sink_name: &str) -> Option<String> {
        self.phones.sink_output_id(sink_name)
    }

    fn open_input(&self, id: &str, channels: usize, mut callback: InputCallback) -> Result<Box<dyn AudioLine>, AudioError> {
        let tape = Arc::new(Mutex::new(Tape { samples: Vec::with_capacity(self.seconds * RATE), ..Tape::default() }));
        self.tapes.lock().unwrap().push((id.to_owned(), tape.clone()));
        let taped: InputCallback = Box::new(move |block, frames, channels, time: &BlockTime| {
            callback(block, frames, channels, time);
            let mut tape = tape.lock().unwrap();
            let began_us = *tape.began_us.get_or_insert(time.at_us);
            let due_us = began_us + tape.samples.len() as f64 / RATE as f64 * 1e6;
            if tape.samples.len() + block.len() <= tape.samples.capacity() {
                tape.uneven_us = tape.uneven_us.max((time.at_us - due_us).abs());
                tape.samples.extend_from_slice(block);
            }
        });
        self.phones.open_input(id, channels, taped)
    }

    fn open_output(&self, id: &str, options: OutputOptions, callback: OutputCallback) -> Result<Box<dyn AudioLine>, AudioError> {
        self.phones.open_output(id, options, callback)
    }
}

pub struct Verdict {
    /// Of every 20 ms of the song that were heard: where they are on the tape less where they are in the song, ms.
    pub places: Vec<f64>,
    /// Which second of the song each of them is.
    pub seconds: Vec<f64>,
    /// Its share that is silence on the tape, and the share that is there but fits nowhere near.
    pub silent_share: f64,
    pub unknown_share: f64,
    /// The song's first sample on the tape, as most of the song says.
    pub begins_at: i64,
    pub pitch: Pitch,
}

#[derive(Default, Debug)]
pub struct Pitch {
    /// Readings, 33 in a second; those with a note on either side; those of them with the same note.
    pub all: u32,
    pub sung: u32,
    pub same: u32,
    /// Difference where both have a note, cents.
    pub cents: Vec<f64>,
}

/// Of every `step`-th sample.
fn likeness(a: &[f32], b: &[f32], step: usize) -> f64 {
    let (mut ab, mut aa, mut bb) = (0f32, 0f32, 0f32);
    for (a, b) in a.iter().step_by(step).zip(b.iter().step_by(step)) {
        ab += a * b;
        aa += a * a;
        bb += b * b;
    }
    f64::from(ab) / (f64::from(aa) * f64::from(bb)).sqrt().max(1e-12)
}

/// The shift among `from..=to` with which the piece of the song at `at` is most like the tape, and how much.
fn find(song: &[f32], tape: &[f32], at: usize, length: usize, step: usize, from: i64, to: i64) -> (i64, f64) {
    let mut best = (0, -1.0);
    for shift in from..=to {
        let begin = at as i64 + shift;
        if begin < 0 || begin as usize + length > tape.len() {
            continue;
        }
        let like = likeness(&song[at..at + length], &tape[begin as usize..begin as usize + length], step);
        if like > best.1 {
            best = (shift, like);
        }
    }
    best
}

/// Where every piece of the song is on the tape. The first and the last second are left out. `None`: it is not the song.
pub fn judge(song: &[f32], tape: &[f32]) -> Option<Verdict> {
    const PIECE: usize = 960;
    let begins_at = begins_at(song, tape)?;
    let (mut places, mut seconds) = (vec![], vec![]);
    let (mut silent, mut unknown, mut pieces) = (0u32, 0u32, 0u32);
    let mut near = begins_at;
    for at in (RATE..song.len().saturating_sub(RATE)).step_by(PIECE) {
        let begin = at as i64 + near;
        if begin < 0 {
            continue;
        }
        if begin as usize + PIECE + 4800 > tape.len() {
            break;
        }
        pieces += 1;
        let there = &tape[begin as usize..begin as usize + PIECE];
        if there.iter().filter(|s| **s == 0.0).count() > PIECE / 10 {
            silent += 1;
            continue;
        }
        let mut found = find(song, tape, at, PIECE, 1, near - 48, near + 48);
        if found.1 < 0.8 {
            found = find(song, tape, at, PIECE, 1, begins_at - 4800, begins_at + 4800);
        }
        // The same note elsewhere is nearly alike.
        if found.1 < 0.95 && (found.0 - near).abs() > 48 {
            unknown += 1;
            continue;
        }
        near = found.0;
        places.push(found.0 as f64 / RATE as f64 * 1e3);
        seconds.push(at as f64 / RATE as f64);
    }
    let share = |n: u32| f64::from(n) / f64::from(pieces.max(1));
    let pitch = pitch(song, tape, begins_at);
    Some(Verdict { places, seconds, silent_share: share(silent), unknown_share: share(unknown), begins_at, pitch })
}

/// The app's own chain (gate, YIN, median) on both, at the same places of the song.
fn pitch(song: &[f32], tape: &[f32], begins_at: i64) -> Pitch {
    const GATE: usize = 480;
    // What was sung before the tape began cannot be compared.
    let skipped = (-begins_at).max(0) as usize;
    let (song, tape) = (&song[skipped..], &tape[(begins_at + skipped as i64) as usize..]);
    let mut chains = [0, 1].map(|n| MicPipeline::new(n, MicChannelSide::Left, RATE as f64));
    let mut callbacks = chains.each_ref().map(|chain| input_callback(vec![chain.input().clone()]));
    let mut pitch = Pitch::default();
    for (n, (a, b)) in song.as_chunks::<GATE>().0.iter().zip(tape.as_chunks::<GATE>().0).enumerate() {
        for (callback, block) in callbacks.iter_mut().zip([a, b]) {
            callback(block, GATE, 1, &BlockTime::default());
        }
        // Every 30 ms.
        if n % 3 != 2 || n < 6 {
            continue;
        }
        let [direct, phone] = chains.each_mut().map(|chain| chain.analyze());
        pitch.all += 1;
        if direct.midi_note > 0.0 || phone.midi_note > 0.0 {
            pitch.sung += 1;
            pitch.same += u32::from(direct.midi_note == phone.midi_note);
        }
        if direct.clarity > 0.9 && phone.clarity > 0.9 && direct.frequency_hz > 0.0 && phone.frequency_hz > 0.0 {
            pitch.cents.push(1200.0 * (phone.frequency_hz / direct.frequency_hz).log2());
        }
    }
    pitch
}

/// CPU seconds of this process' threads since they began, by name (Linux).
pub fn threads_cpu() -> std::collections::BTreeMap<String, f64> {
    let mut all = std::collections::BTreeMap::new();
    for task in fs::read_dir("/proc/self/task").into_iter().flatten().flatten() {
        let read = |file: &str| fs::read_to_string(task.path().join(file)).unwrap_or_default();
        let ns: f64 = read("schedstat").split(' ').next().and_then(|ns| ns.parse().ok()).unwrap_or(0.0);
        *all.entry(read("comm").trim().to_owned()).or_default() += ns / 1e9;
    }
    all
}

/// Memory this process has in use, MB (Linux).
pub fn memory_mb() -> f64 {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmRSS:"));
    line.and_then(|line| line.trim().trim_end_matches(" kB").parse::<f64>().ok()).unwrap_or(0.0) / 1024.0
}

/// Where the sound is in the song, looked for anew every 200 ms: (song's second, place in ms) wherever it changes by more
/// than half a ms. For finding out who moved it.
pub fn moves(song: &[f32], tape: &[f32], begins_at: i64) -> Vec<(f64, f64)> {
    let mut moves: Vec<(f64, f64)> = vec![];
    let mut near = begins_at;
    for at in (0..song.len().saturating_sub(4800)).step_by(RATE / 5) {
        let mut found = find(song, tape, at, 1920, 1, near - 24, near + 24);
        if found.1 < 0.8 {
            found = find(song, tape, at, 1920, 1, begins_at - 9600, begins_at + 9600);
        }
        let (shift, like) = found;
        let place = if like > 0.8 {
            near = shift;
            shift as f64 / RATE as f64 * 1e3
        } else {
            f64::NAN
        };
        if moves.last().is_none_or(|(_, before)| (place - before).abs() > 0.5 || place.is_nan() != before.is_nan()) {
            moves.push((at as f64 / RATE as f64, place));
        }
    }
    moves
}

/// Where the song begins on a tape. By a whole second with several notes: a single note comes again elsewhere.
pub fn begins_at(song: &[f32], tape: &[f32]) -> Option<i64> {
    let reach = 20 * RATE as i64;
    let at = |part: f64| find(song, tape, (part * song.len() as f64) as usize, RATE, 25, -reach, reach);
    [0.2, 0.4, 0.6].into_iter().map(at).find(|(_, like)| *like > 0.9).map(|(shift, _)| shift)
}
