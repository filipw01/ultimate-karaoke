use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use uk_core::playback::GameClock;

use crate::player::MediaPlayer;
use crate::types::MediaState;

/// Above this, changing the speed would take too long.
const SEEK_THRESHOLD_SEC: f64 = 0.35;
const NUDGE_THRESHOLD_SEC: f64 = 0.05;
const SETTLED_THRESHOLD_SEC: f64 = 0.02;
const NUDGE_SPEED: f64 = 0.02;
const PERIOD: Duration = Duration::from_millis(50);
/// A seek needs a moment before the position means anything. Without it a slow stream got a new seek every 50 ms.
const STEPS_AFTER_SEEK: u8 = 3;

/// What a follower sees at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    pub state: MediaState,
    pub position_sec: f64,
    /// Where the follower should be: game time + offset.
    pub target_sec: f64,
    pub clock_running: bool,
    pub clock_speed: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Correction {
    Play,
    Pause,
    Speed(f64),
    Seek(f64),
}

/// The rule that keeps a silent picture (or a second audio file) with the game clock: far off → seek; a little off →
/// slightly faster or slower than the clock; play and pause as the clock does. Pure.
#[derive(Debug, Clone, Copy)]
pub struct FollowRule {
    base_speed: f64,
    /// The changed speed while one is in use.
    nudge: Option<f64>,
    wait_steps: u8,
    last_drift_sec: f64,
}

impl Default for FollowRule {
    fn default() -> Self {
        Self { base_speed: 1.0, nudge: None, wait_steps: 0, last_drift_sec: 0.0 }
    }
}

impl FollowRule {
    /// Last measured drift in seconds (player − target).
    pub fn last_drift_sec(&self) -> f64 {
        self.last_drift_sec
    }

    pub fn step(&mut self, m: Moment) -> Vec<Correction> {
        let mut out = vec![];
        match m.state {
            MediaState::Idle | MediaState::Loading | MediaState::Error | MediaState::Ended => return out,
            MediaState::Ready | MediaState::Paused if m.clock_running => out.push(Correction::Play),
            MediaState::Playing if !m.clock_running => return vec![Correction::Pause],
            _ => {}
        }
        if !m.clock_running {
            return out;
        }

        // Slowed down (practising): the follower runs at the clock's speed, nudged around it.
        if (m.clock_speed - self.base_speed).abs() > 0.001 {
            self.base_speed = m.clock_speed;
            self.nudge = None;
            out.push(Correction::Speed(m.clock_speed));
        }
        if self.wait_steps > 0 || m.state == MediaState::Buffering {
            self.wait_steps = self.wait_steps.saturating_sub(1);
            return out;
        }

        let drift = m.position_sec - m.target_sec;
        self.last_drift_sec = drift;
        if drift.abs() > SEEK_THRESHOLD_SEC {
            out.push(Correction::Seek(m.target_sec));
            self.wait_steps = STEPS_AFTER_SEEK;
            self.reset_speed(&mut out);
        } else if drift.abs() > NUDGE_THRESHOLD_SEC {
            let speed = self.base_speed * (1.0 - drift.signum() * NUDGE_SPEED);
            if self.nudge != Some(speed) {
                self.nudge = Some(speed);
                out.push(Correction::Speed(speed));
            }
        } else if drift.abs() < SETTLED_THRESHOLD_SEC {
            self.reset_speed(&mut out);
        }
        out
    }

    fn reset_speed(&mut self, out: &mut Vec<Correction>) {
        if self.nudge.take().is_some() {
            out.push(Correction::Speed(self.base_speed));
        }
    }
}

fn position_now(player: &dyn MediaPlayer) -> f64 {
    let report = player.report();
    if player.state() == MediaState::Playing { report.now_sec(player.speed()) } else { report.position_sec }
}

/// [`FollowRule`] at work on a player, on a thread of its own, until dropped.
pub struct ClockFollower {
    drift_bits: Arc<AtomicU64>,
    /// Dropping it ends the thread at once.
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl ClockFollower {
    pub fn start(player: Arc<dyn MediaPlayer>, clock: Arc<dyn GameClock + Send + Sync>, offset_sec: f64) -> Self {
        let (stop, stopped) = mpsc::channel::<()>();
        let drift_bits = Arc::new(AtomicU64::new(0));
        let drift = drift_bits.clone();
        let thread = std::thread::Builder::new()
            .name(format!("follow:{}", player.name()))
            .spawn(move || {
                let mut rule = FollowRule::default();
                while stopped.recv_timeout(PERIOD) == Err(mpsc::RecvTimeoutError::Timeout) {
                    let corrections = rule.step(Moment {
                        state: player.state(),
                        target_sec: clock.position_sec() + offset_sec,
                        position_sec: position_now(player.as_ref()),
                        clock_running: clock.is_running(),
                        clock_speed: clock.speed(),
                    });
                    drift.store(rule.last_drift_sec().to_bits(), Ordering::Relaxed);
                    for c in corrections {
                        match c {
                            Correction::Play => player.play(),
                            Correction::Pause => player.pause(),
                            Correction::Speed(speed) => player.set_speed(speed),
                            Correction::Seek(to) => {
                                log::debug!("{}: drift {:.0} ms, seek", player.name(), rule.last_drift_sec() * 1000.0);
                                player.seek(to);
                            }
                        }
                    }
                }
            })
            .expect("a thread can be started");
        Self { drift_bits, stop: Some(stop), thread: Some(thread) }
    }

    /// Last measured drift in seconds, for diagnostics.
    pub fn last_drift_sec(&self) -> f64 {
        f64::from_bits(self.drift_bits.load(Ordering::Relaxed))
    }
}

impl Drop for ClockFollower {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
