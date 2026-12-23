use std::sync::{Arc, Mutex};

use uk_core::playback::GameClock;
use uk_media::{ClockInput, MediaGameClock, Report};

/// An audio player and a steady clock the test moves by hand.
#[derive(Clone, Copy)]
struct Rig {
    now: f64,
    reported: f64,
    age: f64,
    playing: bool,
    origin: f64,
}

impl Default for Rig {
    fn default() -> Self {
        Self { now: 0.0, reported: 0.0, age: 0.0, playing: true, origin: 0.0 }
    }
}

#[derive(Clone)]
struct Hand(Arc<Mutex<Rig>>);

impl Hand {
    fn set(&self, change: impl FnOnce(&mut Rig)) {
        change(&mut self.0.lock().unwrap());
    }

    fn get(&self) -> Rig {
        *self.0.lock().unwrap()
    }
}

impl ClockInput for Hand {
    fn report(&self) -> Report {
        Report { position_sec: self.get().reported, age_sec: self.get().age }
    }

    fn is_playing(&self) -> bool {
        self.get().playing
    }

    fn speed(&self) -> f64 {
        1.0
    }

    fn now_sec(&self) -> f64 {
        self.get().now
    }
}

impl Rig {
    fn clock(self) -> (Hand, MediaGameClock) {
        let hand = Hand(Arc::new(Mutex::new(self)));
        (hand.clone(), MediaGameClock::new(hand, self.origin))
    }
}

fn assert_near(expected: f64, actual: f64, tolerance: f64) {
    assert!((expected - actual).abs() < tolerance, "expected {expected}, got {actual}");
}

#[test]
fn position_sec_subtracts_origin() {
    let (_, clock) = Rig { reported: 25.0, playing: false, origin: 19.5, ..Default::default() }.clock();
    assert_near(5.5, clock.position_sec(), 1e-3);
}

#[test]
fn position_sec_never_negative() {
    let (_, clock) = Rig { reported: 1.0, playing: false, origin: 5.0, ..Default::default() }.clock();
    assert_eq!(clock.position_sec(), 0.0);
}

#[test]
fn paused_follows_the_audio_exactly() {
    let (hand, clock) = Rig { reported: 10.0, playing: false, ..Default::default() }.clock();

    hand.set(|r| r.now = 1.0);
    assert_near(10.0, clock.position_sec(), 1e-6);
    hand.set(|r| r.reported = 42.0); // seek while paused
    assert_near(42.0, clock.position_sec(), 1e-6);
}

#[test]
fn playing_advances_with_the_wall_clock_between_reports() {
    let (hand, clock) = Rig { reported: 10.0, ..Default::default() }.clock();
    clock.position_sec();

    hand.set(|r| r.now = 0.016);
    assert_near(10.016, clock.position_sec(), 1e-4);
    hand.set(|r| r.now = 0.300); // no report for 300 ms: keeps running
    assert_near(10.300, clock.position_sec(), 1e-4);
}

#[test]
fn audio_behind_holds_instead_of_going_backwards() {
    let (hand, clock) = Rig { reported: 10.0, ..Default::default() }.clock();
    clock.position_sec();

    hand.set(|r| r.now = 0.100);
    let ahead = clock.position_sec(); // 10.100
    hand.set(|r| r.reported = 10.060); // the audio says 40 ms earlier
    let held = clock.position_sec();
    hand.set(|r| r.now = 0.120);
    let still_held = clock.position_sec();

    assert!(held >= ahead, "never backwards");
    assert_near(held, still_held, 1e-6);
}

#[test]
fn audio_ahead_jumps_forward() {
    let (hand, clock) = Rig { reported: 10.0, ..Default::default() }.clock();
    clock.position_sec();

    hand.set(|r| (r.now, r.reported) = (0.050, 10.090)); // the audio is 40 ms ahead of the timer
    assert!(clock.position_sec() > 10.075);
}

#[test]
fn big_jump_follows_immediately() {
    let (hand, clock) = Rig { reported: 10.0, ..Default::default() }.clock();
    clock.position_sec();

    hand.set(|r| (r.now, r.reported) = (0.02, 70.0)); // seek
    assert_near(70.0, clock.position_sec(), 1e-3);
}

#[test]
fn jittery_reports_stay_monotonic_and_close() {
    // mpv-like: a report every ~50 ms, each off by up to ±15 ms. Screens read at 60 Hz.
    let (hand, clock) = Rig::default().clock();
    let mut random = 7u64;
    let mut noise = || {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (random >> 33) as f64 / (1u64 << 31) as f64 - 0.5
    };
    let mut last = clock.position_sec();
    let mut next_report = 0.0;
    for frame in 0..600 {
        let t = f64::from(frame) / 60.0;
        hand.set(|r| {
            r.now = t;
            if t >= next_report {
                r.reported = (t + noise() * 0.03).max(0.0);
                next_report += 0.05;
            }
        });

        let p = clock.position_sec();
        assert!(p >= last - 1e-9, "went backwards at {t:.3}: {p} < {last}");
        assert_near(t, p, 0.05);
        last = p;
    }
}

#[test]
fn is_running_reflects_player() {
    let (hand, clock) = Rig { playing: false, ..Default::default() }.clock();

    assert!(!clock.is_running());
    hand.set(|r| r.playing = true);
    assert!(clock.is_running());
}

/// The follower looks 20 times a second, and a report may be 60 ms old by then. A clock that ignores this takes the age for being ahead
/// and stands still again and again.
#[test]
fn a_report_seen_late_does_not_stop_the_clock() {
    let (hand, clock) = Rig::default().clock();
    clock.position_sec();
    for step in 1..200 {
        let t = f64::from(step) * 0.05;
        let reported = (t / 0.064).floor() * 0.064;
        hand.set(|r| (r.now, r.reported, r.age) = (t, reported, t - reported));
        assert_near(t, clock.position_sec(), 1e-6);
    }
}

/// The sound begins later than the picture. Until then the reports are one picture ahead of it, then they are the sound's:
/// the clock stands still for that long, and never goes back.
#[test]
fn waits_for_a_sound_that_begins_behind_the_picture() {
    let (hand, clock) = Rig::default().clock();
    let (frame_sec, begins) = (0.040, 1.0);
    let mut last = clock.position_sec();
    for step in 1..500 {
        let t = f64::from(step) * 0.004;
        let frame = (t / frame_sec).floor() * frame_sec;
        hand.set(|r| (r.now, r.reported, r.age) = (t, if t < begins { frame + frame_sec } else { frame }, t - frame));
        let p = clock.position_sec();
        assert!(p >= last, "went backwards at {t:.3}: {p} < {last}");
        assert!(p - last < 0.045, "jumped at {t:.3}: from {last} to {p}");
        last = p;
        if t > begins + 2.0 * frame_sec {
            assert_near(t, p, 0.011);
        }
    }
}
