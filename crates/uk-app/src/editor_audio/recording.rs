//! Singing a passage again. The song plays from before it, and what comes back is exactly as long as the passage and in
//! time with it.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread;
use std::time::{Duration, Instant};

use uk_audio::clock;
use uk_audio::editor::{Command, decode};
use uk_audio::mics::{Recorder, Take};
use uk_audio::wav::WavWriter;
use uk_core::localization::text;

use super::microphone::EditorMic;
use super::take::Sung;
use super::{EditorAudio, EditorMessage, Inner, MicrophoneMessage, OpenSong, SongRange, State, nothing_open, output_missing};
use crate::{Answer, lock};

const LOOK_EVERY: Duration = Duration::from_millis(5);
const METER_EVERY: Duration = Duration::from_millis(33);
/// The output takes a command with its next block.
const START_TIMEOUT: Duration = Duration::from_secs(2);

/// The recording under way, for whoever ends it.
#[derive(Default)]
pub struct Recording {
    stopped: AtomicBool,
    keep: AtomicBool,
}

impl Recording {
    pub fn stop(&self, keep: bool) {
        self.keep.store(keep, Relaxed);
        self.stopped.store(true, Relaxed);
    }

    fn is_stopped(&self) -> bool {
        self.stopped.load(Relaxed)
    }
}

impl EditorAudio {
    /// A WAV file of the passage, sung into the open microphone; empty if it was thrown away. Takes as long as the passage
    /// and its lead-in, which is in time of the song like everything here: at half the `speed` it takes twice as long, and so
    /// does the file. Stopped early, it is what there is until then.
    pub fn record(&self, passage: SongRange, lead_in_ms: f64, speed: f64) -> Answer<Vec<u8>> {
        let inner = &self.inner;
        let recording = Arc::new(Recording::default());
        let (id, mic) = {
            let mut state = lock(&inner.state);
            if state.recording.is_some() {
                return Err(text::get("recorder.busy", "Not while a passage is being recorded"));
            }
            let no_mic = || text::get("recorder.no_microphone", "Choose a microphone first");
            let State { song, mic, .. } = &mut *state;
            let song = song.as_ref().ok_or_else(nothing_open)?;
            let mic = mic.as_mut().ok_or_else(no_mic)?;
            // Some systems let only one have it. Closing it waits for its thread, which does not need this lock.
            mic.engine = None;
            let answer = (song.id, mic.binding.clone());
            state.recording = Some(recording.clone());
            state.stop_take();
            state.take = None;
            answer
        };
        let take = Recorder::open(&*inner.backend, &mic).map_err(|e| e.to_string()).and_then(|recorder| {
            let delay_ms = inner.sung_after_ms(&mic) - recorder.latency_sec() * 1e3;
            let delay_us = delay_ms.max(0.0) * 1e3;
            let job = Job { inner, id, recording: &recording, passage, speed: speed.clamp(0.25, 1.0), delay_us, recorder };
            job.run(lead_in_ms.max(0.0))
        });
        let (wav, sung) = take.map(Option::unzip).map_or_else(|e| (Err(e), None), |(wav, sung)| (Ok(wav), sung));
        inner.after_recording(id, &recording, passage, sung);
        wav.map(Option::unwrap_or_default)
    }

    /// `keep`: [`record`](Self::record) gives what there is. False: it is thrown away.
    pub fn stop_recording(&self, keep: bool) {
        if let Some(recording) = &lock(&self.inner.state).recording {
            recording.stop(keep);
        }
    }
}

impl Inner {
    /// Everything as it was, the playhead at the passage's end.
    fn after_recording(self: &Arc<Self>, id: u64, recording: &Arc<Recording>, passage: SongRange, take: Option<Sung>) {
        let mut state = lock(&self.state);
        let State { song, mic, recording: now, take: last_take, .. } = &mut *state;
        if !now.as_ref().is_some_and(|r| Arc::ptr_eq(r, recording)) {
            // Closed meanwhile.
            return;
        }
        *now = None;
        *last_take = take.map(Arc::new);
        if let Some(song) = song.as_mut().filter(|s| s.id == id) {
            let end = song.sample(passage.end_ms);
            let (region, speed) = (song.region, song.speed);
            song.end_count_in();
            for command in [Command::Pause, Command::Loop(region), Command::Speed(speed), Command::Seek(end)] {
                song.playback.send(command);
            }
        }
        if let Some(mic) = mic.as_mut().filter(|m: &&mut EditorMic| m.engine.is_none())
            && let Err(e) = self.start_microphone(mic)
        {
            log::warn!("Editor: the microphone did not open again: {e}");
            self.tell(EditorMessage::Microphone(MicrophoneMessage { lost: true, ..Default::default() }));
        }
    }
}

struct Job<'a> {
    inner: &'a Arc<Inner>,
    id: u64,
    recording: &'a Recording,
    passage: SongRange,
    speed: f64,
    /// From the moment the song is heard to the moment a note sung with it reaches the microphone's converter.
    delay_us: f64,
    recorder: Recorder,
}

impl Job<'_> {
    /// The WAV file, as bytes and as it is kept; `None` if it was thrown away.
    fn run(mut self, lead_in_ms: f64) -> Answer<Option<(Vec<u8>, Sung)>> {
        let folder = tempfile::TempDir::with_prefix("uk-take-").map_err(|e| e.to_string())?;
        let path = folder.path().join("take.wav");
        let from_ms = self.passage.start_ms - lead_in_ms;
        let Some(heard_at_us) = self.play_from(from_ms)? else {
            return Ok(None);
        };

        let from_us = heard_at_us + lead_in_ms * 1e3 / self.speed + self.delay_us;
        let length_us = (self.passage.end_ms - self.passage.start_ms).max(0.0) * 1e3 / self.speed;
        self.recorder.record(&path, from_us, Some(from_us + length_us)).map_err(|e| e.to_string())?;
        let mut next_meter = Instant::now();
        while !self.recorder.is_complete() && !self.recording.is_stopped() {
            if !self.recorder.is_active() {
                self.tell_level(true);
                return Err(text::get("mic.disconnected", "Microphone disconnected"));
            }
            if Instant::now() >= next_meter {
                next_meter += METER_EVERY;
                self.tell_level(false);
            }
            thread::sleep(LOOK_EVERY);
        }
        let is_complete = self.recorder.is_complete();
        if !is_complete && !self.recording.keep.load(Relaxed) {
            return Ok(None);
        }
        let take = self.recorder.finish().map_err(|e| e.to_string())?;
        if take.dropped_frames > 0 {
            return Err(text::get("recorder.gaps", "The recording has gaps: the computer was too busy. Sing it once more."));
        }
        if take.frames == 0 {
            return Ok(None);
        }
        let wav = exactly(&path, &take, from_us, is_complete.then_some(length_us))?;
        Ok(Some((wav, Sung { path, _folder: folder })))
    }

    /// Plays from there. When `from_ms` is heard; `None` if it was stopped before that. Before the song there is silence.
    fn play_from(&self, from_ms: f64) -> Answer<Option<f64>> {
        let is_there = self.with_song(|song| {
            let at = song.sample(from_ms.max(0.0));
            let started = [Command::Pause, Command::Loop(None), Command::Speed(self.speed), Command::Seek(at)];
            let sent = started.into_iter().all(|command| song.playback.send(command));
            let counts = from_ms >= 0.0 || song.begin_count_in(-from_ms / 1e3, self.speed).is_some();
            (sent && counts).then_some(()).ok_or_else(output_missing)
        })?;
        if is_there.is_none() {
            return Ok(None);
        }
        let silence_ends = Instant::now() + Duration::from_secs_f64((-from_ms).max(0.0) / 1e3 / self.speed);
        while Instant::now() < silence_ends {
            if self.recording.is_stopped() {
                return Ok(None);
            }
            self.tell_level(false);
            thread::sleep(METER_EVERY.min(silence_ends.saturating_duration_since(Instant::now())));
        }
        self.with_song(|song| song.playback.send(Command::Play).then_some(()).ok_or_else(output_missing))?;
        // What is told goes on counting until the song is there.
        let asked = Instant::now();
        loop {
            let Some(position) = self.with_song(|song| Ok(song.playback.position()))? else {
                return Ok(None);
            };
            if let Some(p) = position.filter(|p| p.speed > 0.0) {
                self.with_song(|song| {
                    song.end_count_in();
                    Ok(())
                })?;
                return Ok(Some(p.at_us - (p.position_sec * 1e3 - from_ms) * 1e3 / self.speed));
            }
            if asked.elapsed() > START_TIMEOUT {
                return Err(output_missing());
            }
            thread::sleep(LOOK_EVERY);
        }
    }

    /// `None` once it was stopped or the song closed.
    fn with_song<T>(&self, ask: impl FnOnce(&mut OpenSong) -> Answer<T>) -> Answer<Option<T>> {
        let mut state = lock(&self.inner.state);
        match state.song.as_mut().filter(|s| s.id == self.id && !self.recording.is_stopped()) {
            Some(song) => ask(song).map(Some),
            None => Ok(None),
        }
    }

    fn tell_level(&self, lost: bool) {
        let peak = self.recorder.take_peak();
        let heard_sec = lock(&self.inner.heard).at_us(clock::now_us() - self.delay_us);
        let song_ms = heard_sec.map(|sec| sec * 1e3);
        let message = MicrophoneMessage { song_ms, lost, ..MicrophoneMessage::of_peak(peak) };
        self.inner.tell(EditorMessage::Microphone(message));
    }
}

/// The take from `from_us` on: silence where it began late, and cut or filled up to `length_us` if it is to be complete.
fn exactly(path: &Path, take: &Take, from_us: f64, length_us: Option<f64>) -> Answer<Vec<u8>> {
    let rate = f64::from(take.sample_rate_hz);
    let frames = |us: f64| (us / 1e6 * rate).round().max(0.0) as usize;
    let missing = frames(take.started_at_us - from_us);
    let wanted = length_us.map_or(missing + take.frames as usize, frames);
    if missing > 0 || wanted != take.frames as usize {
        let [samples, _] = decode(path)?.channels;
        let mut all = vec![0f32; missing];
        all.extend(samples);
        all.resize(wanted, 0.0);
        let write = || {
            let mut wav = WavWriter::create(path, take.sample_rate_hz, 1)?;
            wav.write(&all)?;
            wav.finish()
        };
        write().map_err(|e: std::io::Error| e.to_string())?;
    }
    std::fs::read(path).map_err(|e| e.to_string())
}
