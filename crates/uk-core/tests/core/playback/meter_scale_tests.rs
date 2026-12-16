use crate::assert_close;
use uk_core::playback::{MeterScale, mpv_amplitude};

const SONG: MeterScale = MeterScale::new(-40.0, 0.0, -10.0, -4.0);

#[test]
fn fraction_is_linear_in_db() {
    for (amplitude, expected) in [
        (1.0, 1.0),   // 0 dBFS = top
        (0.1, 0.5),   // −20 dB = halfway on −40…0
        (0.01, 0.0),  // −40 dB = floor
        (0.001, 0.0), // below the floor stays at 0
        (0.0, 0.0),   // silence
        (2.0, 1.0),   // above the top is clamped
    ] {
        assert_close(expected, SONG.fraction(amplitude), 3);
    }
}

#[test]
fn fraction_follows_the_elements_own_range() {
    let mic = MeterScale::new(-70.0, -20.0, -30.0, -24.0);
    assert_close(0.5, mic.fraction(10f64.powf(-45.0 / 20.0)), 3);
}

#[test]
fn warn_and_clip_are_fractions_on_the_same_scale() {
    assert_close(0.75, SONG.warn_fraction(), 3);
    assert_close(0.9, SONG.clip_fraction(), 3);
}

#[test]
fn fraction_of_db_clamps() {
    for (db, expected) in [(-30.0, 0.25), (-50.0, 0.0), (10.0, 1.0)] {
        assert_close(expected, SONG.fraction_of_db(db), 3);
    }
}

#[test]
fn default_is_music_range() {
    assert_eq!(MeterScale::new(-40.0, 0.0, -8.0, -4.0), MeterScale::MUSIC);
}

#[test]
fn song_and_mic_scales_put_yellow_and_red_at_the_same_place() {
    // The Game Player shows them one under the other: the same number of yellow and red segments.
    let mic = MeterScale::new(-70.0, 0.0, -14.0, -7.0);
    assert_close(MeterScale::MUSIC.warn_fraction(), mic.warn_fraction(), 3);
    assert_close(MeterScale::MUSIC.clip_fraction(), mic.clip_fraction(), 3);
}

mod volume_curve_tests {
    use super::*;

    #[test]
    fn mpv_is_cubic() {
        // mpv's softvol is cubic: 50 % volume = 1/8 amplitude (−18 dB)
        for (volume, expected) in [(1.0, 1.0), (0.5, 0.125), (0.0, 0.0), (-1.0, 0.0)] {
            assert_close(expected, mpv_amplitude(volume), 6);
        }
    }
}
