use crate::assert_close;
use uk_core::timing::latency_model::{DEFAULT_INPUT_DELAY_MS, MicDelay, OutputKind, display_sec, mic_delay, sync_flash_on};

fn calibrated(ms: f64) -> MicDelay {
    MicDelay { ms, calibrated: true }
}

fn estimated(ms: f64) -> MicDelay {
    MicDelay { ms, calibrated: false }
}

#[test]
fn display_time_runs_behind_the_clock_by_the_output_latency() {
    // Bluetooth speaker: heard 250 ms after the app plays it → show lyrics 250 ms later.
    assert_close(9.75, display_sec(10.0, 250.0, 1.0), 6);
}

#[test]
fn display_sec_slowed_down_the_speaker_delay_covers_less_of_the_song() {
    // 250 ms of real time at 0.5× is 125 ms of the song.
    assert_close(9.875, display_sec(10.0, 250.0, 0.5), 6);
}

#[test]
fn mic_delay_calibrated_total_minus_the_output_latency() {
    // Measured tone → note: 400 ms on a speaker whose latency is 250 ms → 150 ms are mic + analysis.
    assert_eq!(calibrated(150.0), mic_delay(Some(400.0), 250.0, OutputKind::Bluetooth));
}

#[test]
fn mic_delay_never_negative() {
    // Latency set larger than what the mic measured (wrong setting): clamp instead of scoring in the future.
    assert_eq!(calibrated(0.0), mic_delay(Some(100.0), 300.0, OutputKind::Other));
}

#[test]
fn mic_delay_not_calibrated_typical_mic_plus_typical_speaker() {
    // Nobody measured anything: the sung pitch reaches the scorer after the speaker and the mic path.
    for (kind, speaker_ms) in [(OutputKind::Other, 0.0), (OutputKind::Bluetooth, 200.0), (OutputKind::Display, 80.0)] {
        assert_eq!(estimated(DEFAULT_INPUT_DELAY_MS + speaker_ms), mic_delay(None, 0.0, kind), "{kind:?}");
    }
}

#[test]
fn mic_delay_not_calibrated_but_speaker_latency_set_only_the_typical_mic() {
    // Test sync set 250 ms: the display already runs 250 ms late, so only the mic path is left.
    assert_eq!(estimated(DEFAULT_INPUT_DELAY_MS), mic_delay(None, 250.0, OutputKind::Bluetooth));
}

#[test]
fn scoring_is_independent_of_when_the_latency_was_set() {
    // Calibrated with latency 0 (not set yet) on a 250 ms speaker: total 400 ms measured.
    // Later the host sets the true 250 ms. Scoring time = display − mic delay must not change.
    let scoring_sec =
        |latency_ms| display_sec(20.0, latency_ms, 1.0) - mic_delay(Some(400.0), latency_ms, OutputKind::Bluetooth).ms / 1000.0;

    assert_close(scoring_sec(0.0), scoring_sec(250.0), 6);
}

#[test]
fn sync_flash_lights_when_the_click_is_heard() {
    for (sec_since_first_click, latency_ms, on) in [
        (0.00, 0.0, true),    // first click, no latency
        (0.15, 0.0, false),   // flash over
        (1.05, 0.0, true),    // next click
        (0.10, 250.0, false), // clicks not heard yet
        (0.30, 250.0, true),  // heard 250 ms after it left the app
        (2.27, 250.0, true),
        (2.40, 250.0, false),
    ] {
        assert_eq!(on, sync_flash_on(sec_since_first_click, latency_ms), "{sec_since_first_click} s, {latency_ms} ms");
    }
}
