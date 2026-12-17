//! Hearing the last take by itself, as it was sung.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use uk_audio::clock;
use uk_audio::editor::{Command, EditorPlayback, Song, Stem, decode_at};
use uk_core::localization::text;

use super::{EditorAudio, Inner, State, nothing_open, output_missing};
use crate::{Answer, lock};

const LOOK_EVERY: Duration = Duration::from_millis(5);
/// How much longer than the take an output may be busy with it.
const TIMEOUT: Duration = Duration::from_secs(2);

/// A take that was kept: a WAV file, deleted with this.
pub struct Sung {
    pub path: PathBuf,
    pub _folder: TempDir,
}

/// One that is heard now.
#[derive(Default)]
pub struct TakePlayer {
    stopped: AtomicBool,
}

impl State {
    pub(super) fn stop_take(&mut self) {
        if let Some(player) = self.take_player.take() {
            player.stopped.store(true, Relaxed);
        }
    }
}

impl EditorAudio {
    /// The last take, as loud as the song in the mix. Returns when it was heard, or stopped: by `false`, by playing the song, by
    /// another recording, by closing. The song pauses for it.
    pub fn play_take(&self, play: bool) -> Answer<()> {
        let inner = &self.inner;
        let player = Arc::new(TakePlayer::default());
        let (take, rate) = {
            let mut state = lock(&inner.state);
            state.stop_take();
            if !play {
                return Ok(());
            }
            if state.recording.is_some() {
                return Err(text::get("recorder.busy", "Not while a passage is being recorded"));
            }
            let take = state.take.clone().ok_or_else(|| "nothing was recorded yet".to_owned())?;
            let song = state.song.as_mut().ok_or_else(nothing_open)?;
            let rate = song.rate;
            if song.playback.position().is_some_and(|p| p.speed > 0.0) {
                song.playback.send(Command::Pause);
            }
            state.take_player = Some(player.clone());
            (take, rate)
        };
        let answer = inner.hear(&take, rate, &player);
        let mut state = lock(&inner.state);
        if state.take_player.as_ref().is_some_and(|p| Arc::ptr_eq(p, &player)) {
            state.take_player = None;
        }
        answer
    }
}

impl Inner {
    fn hear(&self, take: &Sung, rate: u32, player: &TakePlayer) -> Answer<()> {
        let audio = decode_at(&take.path, rate)?;
        let length = Duration::from_secs_f64(audio.frames() as f64 / f64::from(rate));
        let song = Arc::new(Song::new(rate, vec![Stem::new(audio.channels)]));
        let (output, channel_offset) = self.devices.output().ok_or_else(output_missing)?;
        let mut playback = EditorPlayback::open(&*self.backend, &output, channel_offset, song).map_err(|e| e.to_string())?;
        let mut gain = None;
        playback.send(Command::StemGain(0, 0.0));
        playback.send(Command::Play);
        let mut has_played = false;
        let latest_end = Instant::now() + length + TIMEOUT;
        while Instant::now() < latest_end && !player.stopped.load(Relaxed) {
            let wanted = lock(&self.state).song.as_ref().map(|song| song.mix[0]);
            if wanted != gain {
                gain = wanted;
                playback.send(Command::StemGain(0, gain.unwrap_or_default()));
            }
            if !playback.line().is_active() {
                return Err(output_missing());
            }
            match playback.position() {
                Some(p) if p.speed > 0.0 => has_played = true,
                // At its end; the last of it is still in the buffer.
                Some(p) if has_played && clock::now_us() >= p.jump_at_us => break,
                _ => {}
            }
            thread::sleep(LOOK_EVERY);
        }
        Ok(())
    }
}
