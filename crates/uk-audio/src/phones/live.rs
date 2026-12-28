//! A phone's voice for the speakers: as soon as it is safe, not after the [`DELAY_MS`](super::DELAY_MS) of the scoring.
//! It reads the same samples as the [`Placer`] keeps, a little behind the newest one. Like the placer it reads no clock of
//! its own, so a bad Wi-Fi is tested in a moment (`tests/audio/phone_tests.rs`).
//!
//! What is in hand when a piece is taken is the buffer. It is small at first, grows when it ran dry, shrinks slowly while
//! it does not, and is held by playing at most 0.5 % faster or slower, which is also what the two clocks' drift takes.
//! What comes too late is never played: after a stall the voice goes on with what is sung now.

use super::placer::{OUT_RATE, Placer};

/// The least in hand before the next block is due, at first and at the edges, ms.
const FLOOR_MS: f64 = 15.0;
const LOWEST_FLOOR_MS: f64 = 8.0;
const HIGHEST_FLOOR_MS: f64 = 150.0;
/// A phone sends so much at a time: what comes on top of the floor when a block has just arrived.
const BLOCK_MS: f64 = 20.0;
/// Added after running dry, and taken back after so long without.
const GROW_MS: f64 = 10.0;
const SHRINK_MS: f64 = 1.0;
const SHRINK_AFTER_SEC: f64 = 5.0;
/// More in hand than the buffer and this: a backlog, of which the old part is left out.
const BACKLOG_MS: f64 = 80.0;
/// What was sung longer ago than this is not begun with.
const STALE_MS: f64 = 150.0;
/// The speed follows the least in hand of each half second, this much for every ms it is off.
const WINDOW_SEC: f64 = 0.5;
const NUDGE_PER_MS: f64 = 0.0005;
const MAX_NUDGE: f64 = 0.005;
/// Every end and beginning is faded over 5 ms.
const FADE: f32 = (OUT_RATE * 0.005) as f32;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LiveStats {
    /// The buffer now, ms.
    pub floor_ms: f64,
    /// Ran dry: heard as a gap.
    pub gaps: u32,
    /// Left old sound out after a backlog.
    pub skips: u32,
    /// From being sung to being handed to the speakers' mixer, the newest piece, ms; 0: not known.
    pub age_ms: f64,
}

pub struct Live {
    stream: u32,
    /// The next sample to play, a fraction of the phone's count. `None`: not playing.
    at: Option<f64>,
    /// Nothing before this count is played any more.
    from: f64,
    floor_ms: f64,
    /// The least left in hand after a piece, over this window.
    low_ms: f64,
    speed: f64,
    window_frames: f64,
    clean_frames: f64,
    /// How much of the signal is let through: up from 0 at a beginning, down where samples are missing.
    open: f32,
    last: f32,
    /// What was playing when it stopped, fading out.
    tail: f32,
    tail_left: f32,
    stats: LiveStats,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            stream: 0,
            at: None,
            from: 0.0,
            floor_ms: FLOOR_MS,
            low_ms: f64::INFINITY,
            speed: 1.0,
            window_frames: 0.0,
            clean_frames: 0.0,
            open: 0.0,
            last: 0.0,
            tail: 0.0,
            tail_left: 0.0,
            stats: LiveStats::default(),
        }
    }
}

impl Live {
    pub fn stats(&self) -> LiveStats {
        LiveStats { floor_ms: self.floor_ms, ..self.stats }
    }

    /// The next piece at [`OUT_RATE`], to be called in the output's own time. `now_ms`: the core's clock. Not `audible`
    /// (muted, or not asked to send): silence at once. Allocates nothing.
    pub fn render(&mut self, placer: &Placer, now_ms: f64, audible: bool, out: &mut [f32]) {
        let per_ms = placer.rate() / 1e3;
        let end = placer.end() as f64;
        if placer.stream() != self.stream {
            self.stop();
            (self.stream, self.from) = (placer.stream(), 0.0);
        }
        if !audible {
            self.stop();
            self.from = end;
        }
        let step = placer.rate() / OUT_RATE * self.speed;
        let need = out.len() as f64 * step + 2.0;
        let target = (self.floor_ms + BLOCK_MS) * per_ms;
        if let Some(at) = self.at {
            if end - at < need {
                // What did not come in time is not waited for.
                self.stats.gaps += 1;
                self.floor_ms = (self.floor_ms + GROW_MS).min(HIGHEST_FLOOR_MS);
                self.clean_frames = 0.0;
                self.stop();
            } else if end - at > target + BACKLOG_MS * per_ms {
                self.stats.skips += 1;
                self.stop();
                self.from = end - target;
            } else {
                self.low_ms = self.low_ms.min((end - at - need) / per_ms);
            }
        }
        if self.at.is_none() && audible {
            if placer.core_ms(end).is_some_and(|sung_ms| now_ms - sung_ms > STALE_MS) {
                self.from = end;
            } else if end - self.from >= target {
                self.at = Some(end - target);
                (self.low_ms, self.speed, self.window_frames) = (f64::INFINITY, 1.0, 0.0);
            }
        }
        if let Some(sung_ms) = self.at.and_then(|at| placer.core_ms(at)) {
            self.stats.age_ms = now_ms - sung_ms;
        }

        for sample in out.iter_mut() {
            let mut heard = 0.0;
            if let Some(at) = self.at {
                match placer.sample(at) {
                    Some(there) => {
                        self.open = (self.open + 1.0 / FADE).min(1.0);
                        self.last = there;
                    }
                    None => self.open = (self.open - 1.0 / FADE).max(0.0),
                }
                heard = self.last * self.open;
                self.at = Some(at + step);
                self.from = at + step;
            }
            if self.tail_left > 0.0 {
                heard += self.tail * self.tail_left / FADE;
                self.tail_left -= 1.0;
            }
            *sample = heard;
        }
        self.follow(out.len() as f64);
    }

    /// What plays fades out; the next beginning fades in.
    fn stop(&mut self) {
        if self.at.take().is_some() {
            (self.tail, self.tail_left) = (self.last * self.open, FADE);
        }
        self.open = 0.0;
    }

    fn follow(&mut self, frames: f64) {
        if self.at.is_none() {
            return;
        }
        self.window_frames += frames;
        self.clean_frames += frames;
        if self.window_frames >= WINDOW_SEC * OUT_RATE && self.low_ms.is_finite() {
            let off = self.low_ms - self.floor_ms;
            self.speed = 1.0 + (off * NUDGE_PER_MS).clamp(-MAX_NUDGE, MAX_NUDGE);
            (self.low_ms, self.window_frames) = (f64::INFINITY, 0.0);
        }
        if self.clean_frames >= SHRINK_AFTER_SEC * OUT_RATE {
            self.floor_ms = (self.floor_ms - SHRINK_MS).max(LOWEST_FLOOR_MS);
            self.clean_frames = 0.0;
        }
    }
}
