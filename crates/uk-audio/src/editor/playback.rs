use std::f64::consts::{SQRT_2, TAU};
use std::sync::Arc;
use std::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
    fence,
};

use serde::Serialize;

use super::{Command, Mixer, Remote, Song};
use crate::{AudioBackend, AudioError, AudioLine, OutputOptions};

/// Enough for a system that is busy drawing; a click on play is heard soon enough.
const MIN_LATENCY_SEC: f64 = 0.05;
/// A position this far from where the last one leads is a jump, also without a command.
const JUMP_SEC: f64 = 0.02;

/// What is heard when. Send it to the page about 20 times a second, and at once when `jump` has changed; in between
/// the page moves the playhead on by itself ([`position_at`](Self::position_at)). Times are on the core's clock
/// ([`clock::now_us`](crate::clock::now_us)), which the page matches with its own by asking for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackPosition {
    /// Usually a little in the future: the sound is still in the driver's buffer.
    pub at_us: f64,
    /// What is heard at `at_us`.
    pub position_sec: f64,
    /// Seconds of the song per second; 0 = paused or held.
    pub speed: f64,
    pub loop_start_sec: f64,
    /// 0 = no loop.
    pub loop_end_sec: f64,
    /// Counts starts, stops, seeks (however short), and changes of speed and loop. Going round in the loop is none.
    pub jump: u32,
    /// When the last jump is heard. Until then the page goes on with the message before.
    pub jump_at_us: f64,
}

impl PlaybackPosition {
    pub fn position_at(&self, us: f64) -> f64 {
        let position = self.position_sec + (us - self.at_us) / 1e6 * self.speed;
        let length = self.loop_end_sec - self.loop_start_sec;
        if self.loop_end_sec > 0.0 && position >= self.loop_end_sec && length > 0.0 {
            self.loop_start_sec + (position - self.loop_end_sec) % length
        } else {
            position
        }
    }
}

/// The editor's player: a [`Mixer`] on an output. Dropping it closes the output.
pub struct EditorPlayback {
    remote: Remote,
    published: Arc<Published>,
    line: Box<dyn AudioLine>,
}

impl EditorPlayback {
    /// `song` at the output's rate, or at one the device takes. Paused at the start.
    pub fn open(
        backend: &dyn AudioBackend,
        output_device_id: &str,
        channel_offset: usize,
        song: Arc<Song>,
    ) -> Result<Self, AudioError> {
        let rate = f64::from(song.rate);
        let (mut mixer, remote) = Mixer::new(song);
        let published = Arc::new(Published::default());
        let publish = published.clone();
        let mut times = BlockTimes::new(rate);
        let mut last = PlaybackPosition::default();
        let mut jumps = 0;
        let options = OutputOptions { channel_offset, sample_rate_hz: Some(rate), min_latency_sec: MIN_LATENCY_SEC };
        let line = backend.open_output(
            output_device_id,
            options,
            Box::new(move |interleaved, frames, channels, time| {
                let at_us = times.smooth(time.at_us, frames);
                // First, so that a command already shows in what is published about this block.
                mixer.prepare();
                let commanded = std::mem::replace(&mut jumps, mixer.jumps()) != mixer.jumps();
                last = next_position(&last, &mixer, at_us, rate, commanded);
                publish.set(&last);
                if let Some(from_pair) = interleaved.get_mut(channel_offset..) {
                    mixer.render(from_pair, channels);
                }
            }),
        )?;
        Ok(Self { remote, published, line })
    }

    /// Takes effect with the next 512 frames. False if the output has stopped taking commands.
    pub fn send(&mut self, command: Command) -> bool {
        self.remote.send(command)
    }

    /// `None` until the output runs.
    pub fn position(&self) -> Option<PlaybackPosition> {
        self.published.get()
    }

    /// Whether the output still runs, its rate and its drop-outs.
    pub fn line(&self) -> &dyn AudioLine {
        &*self.line
    }
}

/// What to say about the block whose first frame is heard at `at_us`.
/// `commanded`: it was told to jump, however short the way.
fn next_position(last: &PlaybackPosition, mixer: &Mixer, at_us: f64, rate: f64, commanded: bool) -> PlaybackPosition {
    let (position, speed) = mixer.position();
    let (loop_start, loop_end) = mixer.region().unwrap_or_default();
    let (loop_start_sec, loop_end_sec) = (loop_start as f64 / rate, loop_end as f64 / rate);
    let next = PlaybackPosition { at_us, position_sec: position / rate, speed, loop_start_sec, loop_end_sec, ..*last };
    let expected = last.position_at(at_us);
    let goes_on = !commanded
        && speed == last.speed
        && (loop_start_sec, loop_end_sec) == (last.loop_start_sec, last.loop_end_sec)
        && (next.position_sec - expected).abs() < JUMP_SEC;
    if goes_on { next } else { PlaybackPosition { jump: last.jump + 1, jump_at_us: at_us, ..next } }
}

/// The position behind a sequence lock: the callback writes without waiting, a reader reads again if it was disturbed.
#[derive(Default)]
struct Published {
    /// Odd while it is being written; 0: never.
    sequence: AtomicU64,
    values: [AtomicU64; 7],
}

impl Published {
    /// Only the audio callback.
    fn set(&self, p: &PlaybackPosition) {
        let sequence = self.sequence.load(Relaxed);
        self.sequence.store(sequence + 1, Relaxed);
        fence(Release);
        let values = [p.at_us, p.position_sec, p.speed, p.loop_start_sec, p.loop_end_sec, f64::from(p.jump), p.jump_at_us];
        self.values.iter().zip(values).for_each(|(to, value)| to.store(value.to_bits(), Relaxed));
        self.sequence.store(sequence + 2, Release);
    }

    fn get(&self) -> Option<PlaybackPosition> {
        loop {
            let before = self.sequence.load(Acquire);
            if before == 0 {
                return None;
            }
            let values = self.values.each_ref().map(|v| f64::from_bits(v.load(Relaxed)));
            fence(Acquire);
            if before.is_multiple_of(2) && self.sequence.load(Relaxed) == before {
                let [at_us, position_sec, speed, loop_start_sec, loop_end_sec, jump, jump_at_us] = values;
                let jump = jump as u32;
                return Some(PlaybackPosition { at_us, position_sec, speed, loop_start_sec, loop_end_sec, jump, jump_at_us });
            }
            std::hint::spin_loop();
        }
    }
}

/// Smooths the times the driver reports, which jitter by milliseconds, with a delay-locked loop, as JACK does.
struct BlockTimes {
    /// When the next block should come, and how long a frame takes on our clock.
    next_us: f64,
    frame_us: f64,
    nominal_frame_us: f64,
}

impl BlockTimes {
    const BANDWIDTH_HZ: f64 = 0.1;
    /// Further away it is no jitter but a start, a drop-out or a stall.
    const START_OVER_US: f64 = 30_000.0;
    /// No device's clock is further off.
    const MAX_DRIFT: f64 = 0.001;

    fn new(rate: f64) -> Self {
        let frame_us = 1e6 / rate;
        Self { next_us: f64::NEG_INFINITY, frame_us, nominal_frame_us: frame_us }
    }

    fn smooth(&mut self, measured_us: f64, frames: usize) -> f64 {
        if (measured_us - self.next_us).abs() > Self::START_OVER_US {
            self.next_us = measured_us;
            self.frame_us = self.nominal_frame_us;
        }
        let error = measured_us - self.next_us;
        let omega = TAU * Self::BANDWIDTH_HZ * frames as f64 * self.nominal_frame_us / 1e6;
        let at_us = self.next_us + SQRT_2 * omega * error;
        let (slowest, fastest) = (1.0 + Self::MAX_DRIFT, 1.0 - Self::MAX_DRIFT);
        let frame_us = self.frame_us + omega * omega * error / frames.max(1) as f64;
        self.frame_us = frame_us.clamp(self.nominal_frame_us * fastest, self.nominal_frame_us * slowest);
        self.next_us = at_us + frames as f64 * self.frame_us;
        at_us
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_a_drifting_clock_through_jitter() {
        let mut times = BlockTimes::new(48000.0);
        let mut random = 1u32;
        let mut worst = 0f64;
        for n in 0..6000 {
            // The device runs 80 ppm fast; its reports jitter by ±2 ms.
            let truth = 1e6 + f64::from(n) * 512.0 / 48000.0 * 1e6 * (1.0 - 80e-6);
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let jitter = f64::from(random >> 16) / 65536.0 * 4000.0 - 2000.0;
            let at_us = times.smooth(truth + jitter, 512);
            if n > 1500 {
                worst = worst.max((at_us - truth).abs());
            }
        }
        assert!(worst < 400.0, "{worst} µs");
    }

    #[test]
    fn positions_go_round_in_the_loop() {
        let p = PlaybackPosition {
            at_us: 1e6,
            position_sec: 9.0,
            speed: 0.5,
            loop_start_sec: 4.0,
            loop_end_sec: 10.0,
            ..Default::default()
        };
        assert_eq!(9.5, p.position_at(2e6));
        assert_eq!(4.5, p.position_at(4e6));
    }
}
