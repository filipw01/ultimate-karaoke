//! Nothing in an audio callback allocates. The editor's mixer has its own test in `editor/mixer_tests.rs`.

use std::hint::black_box;
use std::sync::Arc;

use uk_audio::mics::input_callback;
use uk_audio::monitor::{MonitorMixer, SyncClicks};
use uk_audio::{BlockTime, realtime};
use uk_core::players::MicChannelSide::{Left, Right};

use crate::support::{FakeBackend, device, pipeline};

#[test]
fn the_counter_sees_an_allocation() {
    assert_eq!(2, realtime::allocations_in(|| drop(black_box(Box::new(1u64)))), "one to allocate, one to free");
}

#[test]
fn mic_monitor_and_click_callbacks_do_not_allocate() {
    let (left, right) = (pipeline(1, Left, 48000.0), pipeline(2, Right, 48000.0));
    let backend = Arc::new(FakeBackend::new(vec![device("out", 0, 2, 44100.0)]));
    let mut monitor = MonitorMixer::new(backend.clone());
    monitor.start("out", 0, &[left.input().clone(), right.input().clone()]);
    monitor.open_if_audible();
    let mut output = backend.output.lock().unwrap().take().unwrap();
    let mut input = input_callback(vec![left.input().clone(), right.input().clone()]);
    let mut clicks = SyncClicks::new(44100.0, 1.0);

    let block: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.05).sin()).collect();
    let mut out = vec![0f32; 1024];
    let time = BlockTime::default();
    let allocations = realtime::allocations_in(|| {
        for frames in [1024, 33, 480, 1].into_iter().cycle().take(400) {
            input(&block[..frames * 2], frames, 2, &time);
            output(&mut out, 512, 2, &time);
            clicks.on_output(&mut out, 512, 2);
        }
    });
    assert_eq!(0, allocations);
}
