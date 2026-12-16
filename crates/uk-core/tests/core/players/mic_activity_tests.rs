use crate::assert_close;
use uk_core::players::mic_activity::level;

#[test]
fn level_is_decibels_above_the_gate() {
    for (rms, gate, expected) in [
        (0.0, 0.003, 0.0),
        (0.002, 0.003, 0.0), // under the gate: room noise
        (0.003, 0.003, 0.0),
        (0.0949, 0.003, 1.0), // 30 dB above the gate
        (1.0, 0.003, 1.0),    // clamped
    ] {
        assert_close(expected, level(rms, gate), 2);
    }
}

#[test]
fn level_halfway_at_15_db_above_the_gate() {
    assert_close(0.5, level(0.003 * 10f64.powf(15.0 / 20.0), 0.003), 3);
}
