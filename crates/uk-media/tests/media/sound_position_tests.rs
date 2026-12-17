//! The rule for a player that shows a picture and plays its sound: where the song is. The numbers are those libmpv gave at
//! 30 pictures a second: its own time is that of the picture about to be shown.

use uk_media::SoundPosition;

const FRAME: f64 = 1.0 / 30.0;

fn assert_near(expected: f64, actual: f64) {
    assert!((expected - actual).abs() < 1e-9, "expected {expected}, got {actual}");
}

#[test]
fn it_is_where_the_sound_is() {
    let mut position = SoundPosition::default();
    assert_near(0.022, position.at(0.067, Some(0.022)));
    assert_near(5.031, position.at(5.067, Some(5.031)));
}

#[test]
fn without_a_sound_position_yet_it_is_mpvs_time() {
    let mut position = SoundPosition::default();
    assert_near(20.0, position.at(20.0, None)); // loaded, paused at #START
    assert_near(1.967, position.at(1.967, None)); // the sound begins later than the picture
    assert_near(1.979, position.at(2.0, Some(1.979)));
}

/// A video whose sound track is missing has only the one time.
#[test]
fn a_video_without_sound_keeps_mpvs_time() {
    let mut position = SoundPosition::default();
    for frame in 0..90 {
        let time = f64::from(frame) * FRAME;
        assert_near(time, position.at(time, None));
    }
}

/// mpv stops telling the sound's position while its last 0.4 s still play, and a video may go on after its sound.
#[test]
fn it_goes_on_evenly_when_the_sound_ends() {
    let mut position = SoundPosition::default();
    let mut last = position.at(7.0, Some(7.0 - FRAME));
    for frame in 1..30 {
        let time = 7.0 + f64::from(frame) * FRAME;
        let now = position.at(time, (frame < 18).then_some(time - FRAME));
        assert_near(FRAME, now - last);
        last = now;
    }
}

/// After a jump the sound may not be known at once: what it was behind before, it is behind now.
#[test]
fn a_jump_lands_where_it_was_asked_to() {
    let mut position = SoundPosition::default();
    position.at(1.0, Some(1.0 - FRAME));
    assert_near(5.0, position.at(5.0 + FRAME, None));
    assert_near(5.0 + FRAME, position.at(5.0 + 2.0 * FRAME, Some(5.0 + FRAME)));
}
