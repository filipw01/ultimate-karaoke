//! The sound of the editor. `packages/editor/src/audio.ts` is the agreement on what it does; here it is done with
//! `uk-audio`'s mixer, microphone and recorder.

mod heard;
mod messages;
mod microphone;
mod recording;
mod sources;
mod take;

use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use uk_audio::AudioBackend;
use uk_audio::editor::{
    Click, Command, EditorPlayback, LoneTone, Plan, PlaybackPosition, Song, Tone, peaks, pitch_line, vocal_trace,
};
use uk_core::localization::text;
use uk_core::players::MicBinding;

use crate::desk::{AudioDesk, MicOption};
use crate::{Answer, lock};

use heard::Heard;
pub use messages::{
    Addresses, AudioPlan, EditorCommand, EditorMessage, Microphone, MicrophoneMessage, Mix, NoteTone, Opened, PlanClick,
    PlaybackMessage, SongRange, Source,
};
use microphone::EditorMic;
use recording::Recording;
use sources::SourceFile;
pub use sources::{Fetch, fetch_from_engine};
use take::{Sung, TakePlayer};

/// How soon the page hears of a jump.
const LOOK_EVERY: Duration = Duration::from_millis(5);
const TELL_EVERY: Duration = Duration::from_millis(50);
/// An output that went away: how often another one is tried.
const RETRY_EVERY: Duration = Duration::from_secs(1);

/// The devices the editor uses: [`AudioDesk`]'s.
pub trait EditorDevices: Send + Sync {
    /// The output and its first channel.
    fn output(&self) -> Option<(String, usize)>;
    fn microphones(&self) -> Vec<MicOption>;
    /// The one the system would take.
    fn default_microphone(&self) -> Option<String>;
    /// From the sound leaving the app to a note sung with it being recognised.
    fn round_trip_ms(&self, mic: &MicBinding) -> f64;
}

impl EditorDevices for AudioDesk {
    fn output(&self) -> Option<(String, usize)> {
        self.game_output()
    }

    fn microphones(&self) -> Vec<MicOption> {
        self.mic_options()
    }

    fn default_microphone(&self) -> Option<String> {
        self.default_input()
    }

    fn round_trip_ms(&self, mic: &MicBinding) -> f64 {
        AudioDesk::round_trip_ms(self, mic)
    }
}

type Listen = Box<dyn Fn(EditorMessage) + Send>;

/// One per app. Everything that says so may be called from any thread; nothing but [`open`](Self::open),
/// [`reload`](Self::reload), the rows of numbers, [`record`](Self::record), [`play_take`](Self::play_take) and opening a
/// microphone takes time.
pub struct EditorAudio {
    inner: Arc<Inner>,
}

struct Inner {
    backend: Arc<dyn AudioBackend>,
    devices: Arc<dyn EditorDevices>,
    fetch: Fetch,
    state: Mutex<State>,
    // Those two are locked last and for a moment: the microphone's thread needs them.
    listener: Mutex<Option<Listen>>,
    heard: Mutex<Heard>,
}

#[derive(Default)]
struct State {
    song: Option<OpenSong>,
    mic: Option<EditorMic>,
    recording: Option<Arc<Recording>>,
    /// The last take.
    take: Option<Arc<Sung>>,
    take_player: Option<Arc<TakePlayer>>,
    /// Counts songs and microphones opened.
    count: u64,
}

struct OpenSong {
    id: u64,
    playback: EditorPlayback,
    /// Of the output; every source is brought to it.
    rate: u32,
    files: Vec<Arc<SourceFile>>,
    /// Where they are; deleted with it.
    folder: TempDir,
    files_made: u32,
    /// Decoded, the newest first.
    loaded: Vec<(Source, Arc<Song>)>,
    source: Source,
    /// The one asked for, which may still be loading.
    wanted: Source,
    /// For another output in this one's place.
    plan: Arc<Plan>,
    mix: [f32; 3],
    speed: f64,
    region: Option<(i64, i64)>,
    /// A recording's lead-in before the song's start: it plays from there, in silence.
    count_in: Option<PlaybackPosition>,
    told: Told,
    lost_since: Option<Instant>,
}

#[derive(Clone, Copy, Default)]
struct Told {
    /// Added to the jumps of this output: those of the ones before it.
    jumps_before: u32,
    last: Option<PlaybackPosition>,
    at: Option<Instant>,
}

impl EditorAudio {
    pub fn new(backend: Arc<dyn AudioBackend>, devices: Arc<dyn EditorDevices>, fetch: Fetch) -> Self {
        let (listener, heard) = (Mutex::new(None), Mutex::new(Heard::default()));
        Self { inner: Arc::new(Inner { backend, devices, fetch, state: Mutex::default(), listener, heard }) }
    }

    /// Who gets the messages from now on. It must return at once and not call the editor's sound.
    pub fn listen(&self, listener: impl Fn(EditorMessage) + Send + 'static) {
        *lock(&self.inner.listener) = Some(Box::new(listener));
    }

    /// In place of the song before, paused at its start.
    pub fn open(&self, addresses: &Addresses) -> Answer<Opened> {
        self.close();
        let inner = &self.inner;
        let (output, channel_offset) = inner.devices.output().ok_or_else(output_missing)?;
        let device = inner.backend.find(&output).ok_or_else(output_missing)?;
        let rate = device.default_sample_rate_hz as u32;

        let folder = TempDir::with_prefix("uk-editor-").map_err(|e| e.to_string())?;
        let (mut files, mut length_sec, mut why, mut files_made) = (vec![], 0f64, None, 0);
        for (source, address) in addresses.each() {
            files_made += 1;
            let path = folder.path().join(files_made.to_string());
            let file = SourceFile::fetch(source, address, path, &inner.fetch).and_then(|f| f.length_sec().map(|sec| (f, sec)));
            match file {
                Ok((file, sec)) => {
                    length_sec = length_sec.max(sec);
                    files.push(file);
                }
                Err(e) => {
                    log::warn!("Editor: {source:?} can't be read: {e}");
                    why.get_or_insert(e);
                }
            }
        }
        let mut first = None;
        files.retain(|file| {
            if first.is_some() {
                return true;
            }
            match file.decode(rate, || None) {
                Ok(song) => first = Some((file.source, song)),
                Err(e) => {
                    log::warn!("Editor: {:?} can't be decoded: {e}", file.source);
                    why.get_or_insert(e);
                }
            }
            first.is_some()
        });
        let Some((source, song)) = first else {
            return Err(why.unwrap_or_else(|| "the song has no sound".into()));
        };

        let playback = EditorPlayback::open(&*inner.backend, &output, channel_offset, song.clone()).map_err(|e| e.to_string())?;
        let mut state = lock(&inner.state);
        state.count += 1;
        let id = state.count;
        state.song = Some(OpenSong {
            id,
            playback,
            rate,
            files,
            folder,
            files_made,
            loaded: vec![(source, song)],
            source,
            wanted: source,
            plan: Arc::default(),
            mix: [1.0, 0.3, 0.3],
            speed: 1.0,
            region: None,
            count_in: None,
            told: Told::default(),
            lost_since: None,
        });
        let watched = Arc::downgrade(inner);
        let watch = move || {
            while Weak::upgrade(&watched).is_some_and(|inner| inner.look(id)) {
                thread::sleep(LOOK_EVERY);
            }
        };
        thread::Builder::new().name("editor position".into()).spawn(watch).map_err(|e| e.to_string())?;
        Ok(Opened { duration_ms: length_sec * 1e3 })
    }

    /// The song and the microphone.
    pub fn close(&self) {
        let (song, mic) = {
            let mut state = lock(&self.inner.state);
            if let Some(recording) = state.recording.take() {
                recording.stop(false);
            }
            state.stop_take();
            state.take = None;
            (state.song.take(), state.mic.take())
        };
        // Devices take a moment to close.
        drop((song, mic));
        *lock(&self.inner.heard) = Heard::default();
    }

    /// Returns at once.
    pub fn send(&self, command: EditorCommand) -> Answer<()> {
        let inner = &self.inner;
        let mut state = lock(&inner.state);
        if state.recording.is_some() {
            return Err(text::get("recorder.busy", "Not while a passage is being recorded"));
        }
        if matches!(command, EditorCommand::Play | EditorCommand::Scrub { ms: Some(_) }) {
            state.stop_take();
        }
        let song = state.song.as_mut().ok_or_else(nothing_open)?;
        if song.lost_since.is_some() && !inner.reopen(song) {
            return Err(output_missing());
        }
        let wanted = song.wanted;
        song.obey(command)?;
        if song.wanted != wanted {
            inner.choose(song);
        }
        Ok(())
    }

    /// `[values per second, values…]`, as little-endian `f32`.
    pub fn peaks(&self, source: Source) -> Answer<Vec<u8>> {
        let song = self.inner.load(source)?;
        let values = peaks(&song.stems[0].mono, song.rate);
        Ok(bytes_of(std::iter::once(uk_audio::editor::PEAKS_PER_SEC as f32).chain(values)))
    }

    /// `[ms from one to the next, n times in ms…, n pitches…]`, as little-endian `f32`. Takes seconds.
    pub fn pitch_line(&self, source: Source) -> Answer<Vec<u8>> {
        let song = self.inner.load(source)?;
        let line = pitch_line(&song.stems[0].mono, song.rate);
        let step_ms = uk_audio::editor::PITCH_LINE_HOP as f64 * 1e3 / f64::from(song.rate);
        let times = line.iter().map(|f| (f.time_sec * 1e3) as f32);
        Ok(bytes_of(std::iter::once(step_ms as f32).chain(times).chain(line.iter().map(|f| f.midi as f32))))
    }

    /// The same in whole notes, as a singer's bar would show it.
    pub fn vocal_trace(&self, source: Source) -> Answer<Vec<u8>> {
        let song = self.inner.load(source)?;
        let trace = vocal_trace(&song.stems[0].mono, song.rate);
        let step_ms = uk_audio::editor::TRACE_STEP_SEC * 1e3;
        let times = trace.iter().map(|f| (f.time_sec * 1e3) as f32);
        Ok(bytes_of(std::iter::once(step_ms as f32).chain(times).chain(trace.iter().map(|f| f.midi_note as f32))))
    }

    /// The engine wrote this source anew; `None`: it is gone. One that is heard is so from now on.
    pub fn reload(&self, source: Source, address: Option<&str>) -> Answer<()> {
        let inner = &self.inner;
        let (id, path) = {
            let mut state = lock(&inner.state);
            let song = state.song.as_mut().ok_or_else(nothing_open)?;
            song.files_made += 1;
            (song.id, song.folder.path().join(song.files_made.to_string()))
        };
        let file = address.map(|address| SourceFile::fetch(source, address, path, &inner.fetch)).transpose()?;
        let is_heard = {
            let mut state = lock(&inner.state);
            // Another song by now: nothing to do any more.
            let Some(song) = state.song.as_mut().filter(|s| s.id == id) else {
                return Ok(());
            };
            song.files.retain(|f| f.source != source);
            song.loaded.retain(|(s, _)| *s != source);
            let is_there = file.is_some();
            song.files.extend(file);
            is_there && song.wanted == source
        };
        if is_heard {
            let sound = inner.load(source)?;
            if let Some(song) = lock(&inner.state).song.as_mut().filter(|s| s.id == id && s.wanted == source) {
                song.change_to(source, sound);
            }
        }
        Ok(())
    }
}

impl Drop for EditorAudio {
    fn drop(&mut self) {
        self.close();
    }
}

impl Inner {
    fn tell(&self, message: EditorMessage) {
        if let Some(listener) = &*lock(&self.listener) {
            listener(message);
        }
    }

    /// A source in memory. The one that is heard and the newest other one stay there.
    fn load(&self, source: Source) -> Answer<Arc<Song>> {
        let (id, rate, file) = {
            let state = lock(&self.state);
            let song = state.song.as_ref().ok_or_else(nothing_open)?;
            let file = song.files.iter().find(|f| f.source == source).cloned();
            (song.id, song.rate, file.ok_or_else(|| format!("the song has no {source:?} sound"))?)
        };
        let loaded = || {
            let state = lock(&self.state);
            let song = state.song.as_ref().filter(|s| s.id == id && s.has(&file))?;
            song.loaded.iter().find(|(s, _)| *s == source).map(|(_, sound)| sound.clone())
        };
        let sound = file.decode(rate, loaded)?;
        if let Some(song) = lock(&self.state).song.as_mut().filter(|s| s.id == id && s.has(&file)) {
            song.loaded.retain(|(s, _)| *s != source);
            song.loaded.insert(0, (source, sound.clone()));
            let (heard, wanted) = (song.source, song.wanted);
            let mut others = 0;
            song.loaded.retain(|(s, _)| {
                others += u32::from(*s != heard && *s != wanted);
                *s == heard || *s == wanted || others <= 1
            });
        }
        Ok(sound)
    }

    /// Plays the wanted source, now or once it is loaded.
    fn choose(self: &Arc<Self>, song: &mut OpenSong) {
        let (id, source) = (song.id, song.wanted);
        if let Some((_, sound)) = song.loaded.iter().find(|(s, _)| *s == source) {
            let sound = sound.clone();
            song.change_to(source, sound);
            return;
        }
        let inner = self.clone();
        thread::spawn(move || {
            let sound = inner.load(source);
            let mut state = lock(&inner.state);
            let Some(song) = state.song.as_mut().filter(|s| s.id == id && s.wanted == source) else {
                return;
            };
            match sound {
                Ok(sound) => song.change_to(source, sound),
                Err(e) => {
                    log::warn!("Editor: {source:?} can't be loaded: {e}");
                    song.wanted = song.source;
                }
            }
        });
    }

    /// Tells the page where the song is, if it is time to. False once this song is closed.
    fn look(&self, id: u64) -> bool {
        let mut state = lock(&self.state);
        let Some(song) = state.song.as_mut().filter(|s| s.id == id) else {
            return false;
        };
        if !song.playback.line().is_active() && song.lost_since.is_none() {
            log::warn!("Editor: the output is gone");
            song.lost_since = Some(Instant::now());
            if let Some(last) = song.told.last {
                let at_us = uk_audio::clock::now_us();
                let position_sec = last.position_at(at_us);
                let stopped =
                    PlaybackPosition { at_us, position_sec, speed: 0.0, jump: last.jump + 1, jump_at_us: at_us, ..last };
                song.told.last = Some(stopped);
                lock(&self.heard).is_at(stopped);
                self.tell(EditorMessage::Playback(song.message(&stopped)));
            }
            return true;
        }
        if song.lost_since.is_some_and(|since| since.elapsed() > RETRY_EVERY) && !self.reopen(song) {
            song.lost_since = Some(Instant::now());
        }
        if song.lost_since.is_some() {
            return true;
        }
        let Some(position) = song.position() else {
            return true;
        };
        lock(&self.heard).is_at(position);
        let jumped = song.told.last.is_none_or(|last| last.jump != position.jump);
        if jumped || position.speed > 0.0 && song.told.at.is_none_or(|at| at.elapsed() >= TELL_EVERY) {
            song.told.last = Some(position);
            song.told.at = Some(Instant::now());
            self.tell(EditorMessage::Playback(song.message(&position)));
        }
        true
    }

    /// The song on the output the game has now, paused where it was.
    fn reopen(&self, song: &mut OpenSong) -> bool {
        let Some((output, channel_offset)) = self.devices.output() else {
            return false;
        };
        let Some((_, sound)) = song.loaded.iter().find(|(s, _)| *s == song.source).cloned() else {
            return false;
        };
        match EditorPlayback::open(&*self.backend, &output, channel_offset, sound) {
            Ok(playback) => song.playback = playback,
            Err(e) => {
                log::warn!("Editor: {e}");
                return false;
            }
        }
        song.lost_since = None;
        let last = song.told.last.unwrap_or_default();
        song.told.jumps_before = last.jump + 1;
        let at = (last.position_sec * f64::from(song.rate)) as i64;
        let [stem, tones, clicks] = song.mix;
        for command in [
            Command::StemGain(0, stem),
            Command::ToneGain(tones),
            Command::ClickGain(clicks),
            Command::Plan(song.plan.clone()),
            Command::Speed(song.speed),
            Command::Loop(song.region),
            Command::Seek(at),
        ] {
            song.playback.send(command);
        }
        true
    }
}

impl OpenSong {
    fn has(&self, file: &Arc<SourceFile>) -> bool {
        self.files.iter().any(|f| Arc::ptr_eq(f, file))
    }

    fn change_to(&mut self, source: Source, sound: Arc<Song>) {
        self.source = source;
        self.playback.send(Command::Song(sound));
    }

    /// `None` until the output runs.
    fn position(&self) -> Option<PlaybackPosition> {
        let position = self.playback.position()?;
        if let Some(begin) = self.count_in {
            return Some(PlaybackPosition { at_us: position.at_us, position_sec: begin.position_at(position.at_us), ..begin });
        }
        Some(PlaybackPosition { jump: position.jump + self.told.jumps_before, ..position })
    }

    /// Counts up to the song's start from `sec` below it.
    fn begin_count_in(&mut self, sec: f64, speed: f64) -> Option<()> {
        let p = self.position()?;
        let jump = p.jump.max(self.told.last.map_or(0, |last| last.jump)) + 1;
        self.count_in =
            Some(PlaybackPosition { at_us: p.at_us, position_sec: -sec, speed, jump, jump_at_us: p.at_us, ..Default::default() });
        Some(())
    }

    fn end_count_in(&mut self) {
        if self.count_in.take().is_some() {
            // It was a jump more than the output knows of.
            self.told.jumps_before += 1;
        }
    }

    fn sample(&self, ms: f64) -> i64 {
        (ms / 1e3 * f64::from(self.rate)).round() as i64
    }

    fn region_of(&self, range: SongRange) -> Option<(i64, i64)> {
        let (start, end) = (self.sample(range.start_ms).max(0), self.sample(range.end_ms));
        (end > start).then_some((start, end))
    }

    fn obey(&mut self, command: EditorCommand) -> Answer<()> {
        let commands = match command {
            EditorCommand::Play => vec![Command::Play],
            EditorCommand::Pause => vec![Command::Pause],
            EditorCommand::Seek { ms } => vec![Command::Seek(self.sample(ms).max(0))],
            EditorCommand::Scrub { ms } => {
                vec![Command::Scrub(ms.map(|ms| self.sample(ms).max(0)))]
            }
            EditorCommand::Loop { r#loop } => {
                self.region = r#loop.and_then(|range| self.region_of(range));
                vec![Command::Loop(self.region)]
            }
            EditorCommand::Speed { speed } => {
                self.speed = speed.clamp(0.25, 1.0);
                vec![Command::Speed(self.speed)]
            }
            EditorCommand::Plan { plan } => {
                self.plan = Arc::new(self.plan_of(&plan));
                vec![Command::Plan(self.plan.clone())]
            }
            EditorCommand::Tone { pitch, length_ms } => {
                let frames = length_ms.map(|ms| self.sample(ms));
                vec![Command::Tone(pitch.map(|pitch| LoneTone { hz: hz_of(pitch), frames }))]
            }
            EditorCommand::Mix { mix } => {
                if self.files.iter().any(|f| f.source == mix.source) {
                    self.wanted = mix.source;
                } else {
                    log::warn!("Editor: the song has no {:?} sound", mix.source);
                }
                self.mix = [mix.song, mix.tones, mix.clicks].map(|gain| gain.clamp(0.0, 1.0) as f32);
                let [song, tones, clicks] = self.mix;
                vec![Command::StemGain(0, song), Command::ToneGain(tones), Command::ClickGain(clicks)]
            }
        };
        // The output still runs, or it would have been noticed; a full queue is one that hangs.
        if commands.into_iter().all(|command| self.playback.send(command)) { Ok(()) } else { Err(output_missing()) }
    }

    fn plan_of(&self, plan: &AudioPlan) -> Plan {
        let tone = |t: &NoteTone| Tone { start: self.sample(t.start_ms), end: self.sample(t.end_ms), hz: hz_of(t.pitch) };
        let click = |c: &PlanClick| Click { at: self.sample(c.at_ms), accent: c.accent };
        Plan::new(plan.tones.iter().map(tone).collect(), plan.clicks.iter().map(click).collect())
    }

    fn message(&self, p: &PlaybackPosition) -> PlaybackMessage {
        let playing = p.speed > 0.0;
        let range = SongRange { start_ms: p.loop_start_sec * 1e3, end_ms: p.loop_end_sec * 1e3 };
        PlaybackMessage {
            playing,
            at_ms: p.at_us / 1e3,
            position_ms: p.position_sec * 1e3,
            speed: if playing { p.speed } else { self.speed },
            r#loop: (p.loop_end_sec > 0.0).then_some(range),
            jump: p.jump,
            jump_at_ms: p.jump_at_us / 1e3,
        }
    }
}

fn hz_of(midi: f64) -> f64 {
    440.0 * ((midi - 69.0) / 12.0).exp2()
}

fn bytes_of(numbers: impl Iterator<Item = f32>) -> Vec<u8> {
    numbers.flat_map(f32::to_le_bytes).collect()
}

fn output_missing() -> String {
    text::get("audio_input.output_missing", "The game output was not found — check Audio Output")
}

fn nothing_open() -> String {
    "no song is open in the editor".into()
}
