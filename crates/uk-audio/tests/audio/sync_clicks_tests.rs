//! Port of `SyncClicksTests.cs`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use uk_audio::monitor::SyncClicks;

#[test]
fn clicks_start_exactly_on_every_period() {
    let mut clicks = SyncClicks::with_clock(1000.0, 1.0, || 0.0);
    let mut buf = vec![0f32; 2 * 3000];
    for block in buf.chunks_mut(1000) {
        clicks.on_output(block, 500, 2);
    }

    // Sound right after 0, 1000 and 2000 frames, silence in between.
    for frame in [1, 1001, 2001] {
        assert_ne!(0.0, buf[2 * frame], "{frame}");
    }
    for frame in [500, 1500] {
        assert_eq!(0.0, buf[2 * frame], "{frame}");
    }
}

#[test]
fn first_click_is_the_earliest_now_minus_written_time() {
    let now = Arc::new(AtomicU64::new(0));
    let clock = now.clone();
    let mut clicks = SyncClicks::with_clock(1000.0, 1.0, move || clock.load(Relaxed) as f64);
    let first = clicks.first_click();
    let mut buf = [0f32; 2 * 100];

    assert_eq!(None, first.at_us());
    now.store(10_000_000, Relaxed);
    clicks.on_output(&mut buf, 100, 2); // 10 s − 0
    clicks.on_output(&mut buf, 100, 2); // prefill: 10 s − 0.1 s
    now.store(10_200_000, Relaxed);
    clicks.on_output(&mut buf, 100, 2); // woken late: 10.2 s − 0.2 s, not earlier

    assert_eq!(Some(9_900_000.0), first.at_us());
}
