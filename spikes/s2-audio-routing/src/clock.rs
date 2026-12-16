//! The game clock and the follower, ported from Ultrastar DJ (`MediaGameClock.cs`, `ClockFollower.cs`) with the
//! clock's tests. Pure: the caller passes what the player reports and the time.

/// A smooth song time that never runs backwards. An own timer drives it; mpv's `time-pos` only corrects it.
pub struct GameClock {
    /// File position that is game time 0 (`#VIDEOGAP` when the video is the audio).
    pub origin_sec: f64,
    time: f64,
    last_now: f64,
    last_reported: f64,
    avg_diff: f64,
    held: bool,
    /// For the report: corrections forward, and how often it had to wait for the audio.
    pub jumps: u32,
    pub holds: u32,
}

const AVG_HISTORY: f64 = 0.7;
const SYNC_THRESHOLD_SEC: f64 = 0.010;
const JUMP_SEC: f64 = 0.25;

impl GameClock {
    pub fn new(origin_sec: f64) -> Self {
        Self { origin_sec, time: f64::NAN, last_now: 0.0, last_reported: f64::NAN, avg_diff: f64::NAN, held: false, jumps: 0, holds: 0 }
    }

    pub fn position_sec(&mut self, reported: f64, playing: bool, speed: f64, now: f64) -> f64 {
        (self.advance(reported, playing, speed, now) - self.origin_sec).max(0.0)
    }

    fn advance(&mut self, reported: f64, playing: bool, speed: f64, now: f64) -> f64 {
        if self.time.is_nan() || !playing {
            self.reset(reported, now);
            return self.time;
        }
        if !self.held {
            self.time += (now - self.last_now) * speed;
        }
        self.last_now = now;
        if reported != self.last_reported {
            self.last_reported = reported;
            self.synchronize(reported, now);
        }
        self.time
    }

    fn synchronize(&mut self, reported: f64, now: f64) {
        let diff = reported - self.time;
        if diff.abs() > JUMP_SEC {
            self.reset(reported, now);
            return;
        }
        self.avg_diff = if self.avg_diff.is_nan() { diff } else { diff * (1.0 - AVG_HISTORY) + self.avg_diff * AVG_HISTORY };
        if self.avg_diff > SYNC_THRESHOLD_SEC {
            self.time += self.avg_diff;
            self.avg_diff = f64::NAN;
            self.held = false;
            self.jumps += 1;
        } else if self.avg_diff < -SYNC_THRESHOLD_SEC {
            self.holds += !self.held as u32;
            self.held = true;
        } else if self.held && diff >= 0.0 {
            self.held = false;
        }
    }

    fn reset(&mut self, reported: f64, now: f64) {
        self.time = reported;
        self.last_reported = reported;
        self.last_now = now;
        self.avg_diff = f64::NAN;
        self.held = false;
    }
}

#[derive(Debug, PartialEq)]
pub enum Follow {
    Nothing,
    Seek(f64),
    Speed(f64),
}

/// Keeps a silent video at `clock + video gap`: far off → seek, a little off → play 2 % faster or slower.
#[derive(Default)]
pub struct Follower {
    nudging: f64,
}

impl Follower {
    /// `base`: the clock's own speed. Called every 50 ms while both play.
    pub fn step(&mut self, visual: f64, target: f64, base: f64) -> Follow {
        let drift = visual - target;
        if drift.abs() > 0.35 {
            self.nudging = 0.0;
            return Follow::Seek(target);
        }
        if drift.abs() > 0.05 {
            let speed = base * (1.0 - drift.signum() * 0.02);
            if self.nudging != speed {
                self.nudging = speed;
                return Follow::Speed(speed);
            }
        } else if self.nudging != 0.0 && drift.abs() < 0.02 {
            self.nudging = 0.0;
            return Follow::Speed(base);
        }
        Follow::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A player and a wall clock the test moves by hand.
    struct Rig { now: f64, reported: f64, playing: bool }
    impl Rig {
        fn at(reported: f64) -> Self { Self { now: 0.0, reported, playing: true } }
        fn read(&self, c: &mut GameClock) -> f64 { c.position_sec(self.reported, self.playing, 1.0, self.now) }
    }
    fn close(a: f64, b: f64, eps: f64) { assert!((a - b).abs() < eps, "{a} is not {b}") }

    #[test]
    fn subtracts_the_origin() {
        let r = Rig { playing: false, ..Rig::at(25.0) };
        close(r.read(&mut GameClock::new(19.5)), 5.5, 1e-3);
    }
    #[test]
    fn never_negative() {
        let r = Rig { playing: false, ..Rig::at(1.0) };
        assert_eq!(r.read(&mut GameClock::new(5.0)), 0.0);
    }
    #[test]
    fn paused_follows_the_audio_exactly() {
        let (mut r, mut c) = (Rig { playing: false, ..Rig::at(10.0) }, GameClock::new(0.0));
        r.now = 1.0;
        close(r.read(&mut c), 10.0, 1e-6);
        r.reported = 42.0;
        close(r.read(&mut c), 42.0, 1e-6);
    }
    #[test]
    fn playing_advances_between_reports() {
        let (mut r, mut c) = (Rig::at(10.0), GameClock::new(0.0));
        r.read(&mut c);
        r.now = 0.016;
        close(r.read(&mut c), 10.016, 1e-4);
        r.now = 0.3;
        close(r.read(&mut c), 10.3, 1e-4);
    }
    #[test]
    fn audio_behind_holds_instead_of_going_back() {
        let (mut r, mut c) = (Rig::at(10.0), GameClock::new(0.0));
        r.read(&mut c);
        r.now = 0.1;
        let ahead = r.read(&mut c);
        r.reported = 10.06;
        let held = r.read(&mut c);
        r.now = 0.12;
        assert!(held >= ahead);
        close(r.read(&mut c), held, 1e-6);
    }
    #[test]
    fn audio_ahead_jumps_forward() {
        let (mut r, mut c) = (Rig::at(10.0), GameClock::new(0.0));
        r.read(&mut c);
        r.now = 0.05;
        r.reported = 10.09;
        assert!(r.read(&mut c) > 10.075);
    }
    #[test]
    fn a_big_jump_is_followed_at_once() {
        let (mut r, mut c) = (Rig::at(10.0), GameClock::new(0.0));
        r.read(&mut c);
        r.now = 0.02;
        r.reported = 70.0;
        close(r.read(&mut c), 70.0, 1e-3);
    }
    #[test]
    fn jittery_reports_stay_monotonic_and_close() {
        let (mut r, mut c) = (Rig::at(0.0), GameClock::new(0.0));
        let (mut seed, mut next, mut last) = (7u64, 0.0, r.read(&mut c));
        for i in 0..600 {
            let t = i as f64 / 60.0;
            r.now = t;
            if t >= next {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                r.reported = (t + ((seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 0.03).max(0.0);
                next += 0.05;
            }
            let p = r.read(&mut c);
            assert!(p >= last - 1e-9, "went backwards at {t}");
            assert!((p - t).abs() <= 0.05, "{p} at {t}");
            last = p;
        }
    }
    #[test]
    fn the_follower_seeks_nudges_and_settles() {
        let mut f = Follower::default();
        assert_eq!(f.step(10.0, 10.5, 1.0), Follow::Seek(10.5));
        assert_eq!(f.step(10.1, 10.0, 1.0), Follow::Speed(0.98));
        assert_eq!(f.step(10.09, 10.0, 1.0), Follow::Nothing);
        assert_eq!(f.step(10.03, 10.0, 1.0), Follow::Nothing);
        assert_eq!(f.step(10.01, 10.0, 1.0), Follow::Speed(1.0));
        assert_eq!(f.step(9.9, 10.0, 1.0), Follow::Speed(1.02));
    }
}
