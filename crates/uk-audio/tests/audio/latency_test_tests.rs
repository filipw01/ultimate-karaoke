//! `LatencyTest.cs` with a loop in place of speaker, air and mic. DJ has no test for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::thread;
use std::time::{Duration, Instant};

use uk_audio::monitor::LatencyTest;
use uk_audio::{AudioError, BlockTime};
use uk_core::players::{MicBinding, MicChannelSide::Left};

use crate::support::{FakeBackend, device};

/// Plays the output into the mic's left channel, `delay_ms` later, in real time until dropped.
struct Loop(Arc<AtomicBool>, Option<thread::JoinHandle<()>>);

impl Loop {
    fn start(backend: &Arc<FakeBackend>, delay_ms: usize, volume: f32) -> Self {
        let (stop, backend) = (Arc::new(AtomicBool::new(false)), backend.clone());
        let stopped = stop.clone();
        let thread = thread::spawn(move || {
            let mut line = std::collections::VecDeque::from(vec![0f32; 48 * delay_ms]);
            let (start, mut blocks) = (Instant::now(), 0);
            while !stopped.load(SeqCst) {
                blocks += 1;
                thread::sleep((start + Duration::from_millis(10) * blocks).saturating_duration_since(Instant::now()));
                if backend.output.lock().unwrap().is_none() {
                    continue;
                }
                line.extend(backend.pull(480, 2).iter().step_by(2));
                let mic: Vec<f32> = line.drain(..480).flat_map(|s| [s * volume, 0.0]).collect();
                backend.push("mic", &mic, 2, &BlockTime::default());
            }
        });
        Self(stop, Some(thread))
    }
}

impl Drop for Loop {
    fn drop(&mut self) {
        self.0.store(true, SeqCst);
        let _ = self.1.take().unwrap().join();
    }
}

fn backend() -> Arc<FakeBackend> {
    Arc::new(FakeBackend::new(vec![device("mic", 2, 0, 48000.0), device("out", 0, 2, 48000.0)]))
}

#[test]
fn measures_the_loop_and_the_analysis() {
    let backend = backend();
    let _loop = Loop::start(&backend, 120, 0.2);
    let mut reported = vec![];
    let result = LatencyTest { trials: 1, ..LatencyTest::default() }
        .run(&*backend, "out", &MicBinding::new("mic", Left), &AtomicBool::new(false), |ms| reported.push(ms))
        .unwrap();
    // 120 ms of loop, 10–20 ms of blocks, 32–76 ms of analysis; more on a busy machine.
    assert!((150.0..300.0).contains(&result.median_ms), "{}", result.median_ms);
    assert_eq!(reported, result.trials_ms);
}

#[test]
fn a_tone_nobody_hears_is_an_error_and_so_is_a_missing_device() {
    let backend = backend();
    let test = LatencyTest { trials: 1, ..LatencyTest::default() };
    let run = |out: &str, mic: &str| test.run(&*backend, out, &MicBinding::new(mic, Left), &AtomicBool::new(false), |_| {});
    assert!(matches!(run("out", "gone"), Err(AudioError::Failed(m)) if m.contains("Mic device not found: gone")));
    assert!(matches!(run("gone", "mic"), Err(AudioError::Failed(m)) if m.contains("Output device not found: gone")));
    let _loop = Loop::start(&backend, 10, 0.0);
    assert!(matches!(run("out", "mic"), Err(AudioError::Failed(m)) if m.contains("was not recognised")));
}

#[test]
fn cancelling_ends_it() {
    let result = LatencyTest::default().run(&*backend(), "out", &MicBinding::new("mic", Left), &AtomicBool::new(true), |_| {});
    assert!(matches!(result, Err(AudioError::Cancelled)));
}
