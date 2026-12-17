use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use uk_core::playback::GameClock;

use crate::lock;
use crate::player::{MediaPlayer, Report};
use crate::types::MediaState;

/// Weight of the previous average in the running difference (USDX: `AVG_HISTORY_FACTOR`).
const AVG_HISTORY: f64 = 0.7;
/// Below this the timer is in sync (USDX: 10 ms).
const SYNC_THRESHOLD_SEC: f64 = 0.010;
/// Further off than this is a seek or a restart, not drift: follow the audio at once.
const JUMP_SEC: f64 = 0.25;

/// What the clock reads: the audio player, or a test.
pub trait ClockInput: Send + Sync {
    /// Position inside the file, as last reported.
    fn report(&self) -> Report;
    fn is_playing(&self) -> bool;
    fn speed(&self) -> f64;
    /// A steady clock of one's own.
    fn now_sec(&self) -> f64;
}

/// The [`GameClock`] of a song: smooth, never backwards, synchronised to the audio player. After UltraStar Deluxe's
/// `TLyricsState.Synchronize`: an own timer drives the time; mpv's `time-pos` (some reports per second, each a little
/// off) only corrects it. The difference is averaged, a timer behind the audio jumps forward, a timer ahead of it
/// holds until the audio has caught up. Seeks are followed at once; while paused the clock is exactly the audio's
/// position. Thread-safe.
pub struct MediaGameClock {
    input: Box<dyn ClockInput>,
    origin_sec: f64,
    timer: Mutex<Timer>,
}

#[derive(Debug, Default)]
struct Timer {
    /// Time, when it was read and the last report; `None` before the first reading.
    running: Option<Running>,
    average_diff: Option<f64>,
    held: bool,
}

#[derive(Debug, Clone, Copy)]
struct Running {
    time: f64,
    now: f64,
    reported: f64,
}

impl MediaGameClock {
    /// `origin_sec`: the file position of game time 0 ([`crate::MediaPlan::audio_origin_sec`]).
    pub fn new(input: impl ClockInput + 'static, origin_sec: f64) -> Self {
        Self { input: Box::new(input), origin_sec, timer: Mutex::default() }
    }

    /// Does not keep the player alive: a clock that outlives its song stands still.
    pub fn for_player(audio: &Arc<dyn MediaPlayer>, origin_sec: f64) -> Self {
        Self::new(PlayerInput { audio: Arc::downgrade(audio), last: Mutex::default(), start: Instant::now() }, origin_sec)
    }
}

impl GameClock for MediaGameClock {
    fn position_sec(&self) -> f64 {
        (lock(&self.timer).advance(self.input.as_ref()) - self.origin_sec).max(0.0)
    }

    fn is_running(&self) -> bool {
        self.input.is_playing()
    }

    fn speed(&self) -> f64 {
        self.input.speed()
    }
}

impl Timer {
    fn advance(&mut self, input: &dyn ClockInput) -> f64 {
        let (now, report, playing) = (input.now_sec(), input.report(), input.is_playing());
        let reported = report.position_sec;
        // The report may have been there for a while. Without its age the timer seemed to be ahead and stood still for a
        // moment, the more so the more rarely somebody looked at the clock.
        let audio = if playing { report.now_sec(input.speed()) } else { reported };
        let Some(mut r) = self.running.filter(|_| playing) else { return self.reset(audio, reported, now) };
        if !self.held {
            r.time += (now - r.now) * input.speed();
        }
        r.now = now;
        if reported != r.reported {
            r.reported = reported;
            let diff = audio - r.time;
            if diff.abs() > JUMP_SEC {
                return self.reset(audio, reported, now);
            }
            let average = self.average_diff.map_or(diff, |a| diff * (1.0 - AVG_HISTORY) + a * AVG_HISTORY);
            self.average_diff = Some(average);
            if average > SYNC_THRESHOLD_SEC {
                // Behind the audio: catch up (forward only, scoring never sees time run back).
                r.time += average;
                self.average_diff = None;
                self.held = false;
            } else if average < -SYNC_THRESHOLD_SEC {
                // Ahead: stand still until the audio has caught up.
                self.held = true;
            } else if self.held && diff >= 0.0 {
                self.held = false;
            }
        }
        self.running = Some(r);
        r.time
    }

    fn reset(&mut self, time: f64, reported: f64, now: f64) -> f64 {
        *self = Self { running: Some(Running { time, now, reported }), average_diff: None, held: false };
        time
    }
}

struct PlayerInput {
    audio: Weak<dyn MediaPlayer>,
    last: Mutex<Report>,
    start: Instant,
}

impl ClockInput for PlayerInput {
    fn report(&self) -> Report {
        let mut last = lock(&self.last);
        if let Some(audio) = self.audio.upgrade() {
            *last = audio.report();
        }
        *last
    }

    fn is_playing(&self) -> bool {
        self.audio.upgrade().is_some_and(|audio| audio.state() == MediaState::Playing)
    }

    fn speed(&self) -> f64 {
        self.audio.upgrade().map_or(1.0, |audio| audio.speed())
    }

    fn now_sec(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
}
