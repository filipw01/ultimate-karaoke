use crate::assert_close;
use uk_core::players::input_gain_scale::{snap_db, to_db, to_gain};

#[test]
fn to_db_clamps_to_the_knob_range() {
    for (gain, expected_db) in [
        (1.0, 0.0),
        (0.1, -20.0),
        (10.0, 20.0),
        (0.7, -3.1),  // an existing 0.7× setting shows as −3.1 dB
        (0.0, -40.0), // silence clamps to the knob's left end
        (0.001, -40.0),
        (100.0, 20.0),
    ] {
        assert_close(expected_db, to_db(gain), 1);
    }
}

#[test]
fn to_gain_clamps_to_the_knob_range() {
    // The last one is clamped to −40 dB.
    for (db, expected_gain) in [(0.0, 1.0), (-20.0, 0.1), (20.0, 10.0), (-60.0, 0.01)] {
        assert_close(expected_gain, to_gain(db), 4);
    }
}

#[test]
fn snap_to_half_db() {
    // Half-dB steps: fine enough to set, coarse enough to keep the settings file tidy.
    for (db, expected) in [(-20.3, -20.5), (-20.2, -20.0), (3.74, 3.5)] {
        assert_close(expected, snap_db(db), 3);
    }
}

#[test]
fn round_trip_keeps_the_setting() {
    assert_close(0.25, to_gain(to_db(0.25)), 6);
}
