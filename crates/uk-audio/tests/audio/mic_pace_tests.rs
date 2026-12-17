//! A microphone stream that falls behind its start, found in what its callback counts. The time is the tests' own.

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use uk_audio::LineStats;
use uk_audio::mics::{MicEngine, MicEvent, MicPace, MicSlot, StreamPace};
use uk_core::players::{MicBinding, MicChannelSide};

use crate::support::{FakeBackend, Noise, device};

const RATE: f64 = 48000.0;
const BLOCK: u64 = 480;

/// What the stream says after `block` blocks, whose last callback came `late_ms` late.
fn stats(block: u64, late_ms: f64) -> LineStats {
    let frames = block * BLOCK;
    LineStats { callbacks: block + 1, frames, ran_sec: frames as f64 / RATE + late_ms / 1e3, ..LineStats::default() }
}

/// Looks at every third block for so many seconds; on top of `late_ms` every third look meets a callback up to 8 ms late.
fn slips(pace: &mut StreamPace, from_sec: u64, to_sec: u64, late_ms: impl Fn(f64) -> f64) -> Vec<f64> {
    let mut noise = Noise(7);
    let looks = (from_sec * 100..to_sec * 100).step_by(3);
    looks
        .filter_map(|block| {
            let jitter_ms = if block % 9 == 0 { f64::from(noise.next().abs()) * 8.0 } else { 0.0 };
            pace.look(&stats(block, late_ms(block as f64 / 100.0) + jitter_ms), RATE)
        })
        .collect()
}

#[test]
fn late_callbacks_are_no_slip() {
    assert!(slips(&mut StreamPace::default(), 0, 60, |_| 0.0).is_empty());
}

#[test]
fn a_lost_cycle_is_one_slip_with_its_length() {
    let slips = slips(&mut StreamPace::default(), 0, 60, |sec| if sec < 20.5 { 0.0 } else { 10.4 });
    assert!(slips.len() == 1 && (slips[0] - 10.4).abs() < 0.1, "{slips:?}");
}

#[test]
fn a_clock_that_runs_off_is_no_slip() {
    // Ten times as far off as a cheap sound card: 60 ms in a minute.
    assert!(slips(&mut StreamPace::default(), 0, 60, |sec| sec).is_empty());
}

#[test]
fn catching_up_is_no_slip() {
    assert!(slips(&mut StreamPace::default(), 0, 60, |sec| if sec < 20.5 { 10.4 } else { 0.0 }).is_empty());
}

#[test]
fn a_stream_opened_again_starts_anew() {
    let mut pace = StreamPace::default();
    assert!(slips(&mut pace, 0, 10, |_| 0.0).is_empty());
    assert!(slips(&mut pace, 0, 10, |_| 50.0).is_empty(), "it is not compared with the one before");
    assert_eq!(1, slips(&mut pace, 10, 20, |_| 60.0).len(), "but with itself");
}

#[test]
fn nothing_is_made_of_a_stream_without_sound_yet() {
    let mut pace = StreamPace::default();
    // The first callback has come, or is just writing down its time.
    assert_eq!(None, pace.look(&LineStats { callbacks: 1, ran_sec: -5000.0, ..LineStats::default() }, RATE));
    assert!(slips(&mut pace, 0, 10, |_| 0.0).is_empty());
}

#[test]
fn too_few_looks_do_not_make_a_second() {
    // The analysis hardly gets the processor: every look meets a late callback, then it is as before.
    let mut pace = StreamPace::default();
    assert!(slips(&mut pace, 0, 10, |_| 0.0).is_empty());
    let looks = (0..8).filter_map(|n| pace.look(&stats(1000 + n * 40, 7.0), RATE));
    assert_eq!(0, looks.count());
    assert!(slips(&mut pace, 14, 20, |_| 0.0).is_empty());
}

#[test]
fn the_engine_counts_the_slips_of_its_streams() {
    let backend = Arc::new(FakeBackend::new(vec![device("dongle", 2, 0, RATE)]));
    let slot = MicSlot { player_id: 1, mic: MicBinding::new("dongle", MicChannelSide::Left), input_gain: 1.0, threshold: 0.003 };
    let (send, analyzed) = channel();
    let engine = MicEngine::start(backend.clone(), &[slot], move |event| {
        if matches!(event, MicEvent::Analyzed(_)) {
            let _ = send.send(());
        }
    });
    assert_eq!((0, 0.0), (engine.pace().slips, engine.pace().slipped_ms));

    // A second passes in ten looks.
    for look in 1..=45 {
        *backend.stats.lock().unwrap() = stats(look * 11, if look < 20 { 0.0 } else { 10.0 });
        analyzed.recv_timeout(Duration::from_secs(2)).unwrap();
    }
    let MicPace { slips, slipped_ms, longest_gap_ms } = engine.pace();
    assert!(slips == 1 && (slipped_ms - 10.0).abs() < 0.1, "{slips} slips, {slipped_ms} ms");
    assert!((20.0..1000.0).contains(&longest_gap_ms), "{longest_gap_ms}");
}
