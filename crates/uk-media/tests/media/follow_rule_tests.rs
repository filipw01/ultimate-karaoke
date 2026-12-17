//! DJ tests its `ClockFollower` by hand; as a pure rule it can be tested.

use uk_media::Correction::{Pause, Play, Seek, Speed};
use uk_media::{FollowRule, MediaState, Moment};

const PLAYING: Moment =
    Moment { state: MediaState::Playing, position_sec: 10.0, target_sec: 10.0, clock_running: true, clock_speed: 1.0 };

fn drifted(by_sec: f64) -> Moment {
    Moment { position_sec: PLAYING.target_sec + by_sec, ..PLAYING }
}

#[test]
fn starts_and_stops_with_the_clock() {
    let mut rule = FollowRule::default();
    assert_eq!(rule.step(Moment { state: MediaState::Ready, ..PLAYING }), [Play]);
    assert_eq!(rule.step(Moment { clock_running: false, ..PLAYING }), [Pause]);
    assert_eq!(rule.step(Moment { state: MediaState::Paused, clock_running: false, ..PLAYING }), []);
}

#[test]
fn small_drift_changes_the_speed_until_it_is_gone() {
    let mut rule = FollowRule::default();
    assert_eq!(rule.step(drifted(0.03)), []);
    assert_eq!(rule.step(drifted(0.08)), [Speed(0.98)]);
    assert_eq!(rule.step(drifted(0.07)), [], "once is enough");
    assert_eq!(rule.step(drifted(0.03)), [], "goes on until it is settled");
    assert_eq!(rule.step(drifted(0.01)), [Speed(1.0)]);
    assert_eq!(rule.step(drifted(-0.08)), [Speed(1.02)]);
}

#[test]
fn large_drift_seeks_once_and_waits_for_it() {
    let mut rule = FollowRule::default();
    assert_eq!(rule.step(drifted(-2.0)), [Seek(10.0)]);
    for _ in 0..3 {
        assert_eq!(rule.step(drifted(-2.0)), [], "the seek is still on its way");
    }
    assert_eq!(rule.step(drifted(-2.0)), [Seek(10.0)]);
}

#[test]
fn a_seek_ends_a_changed_speed() {
    let mut rule = FollowRule::default();
    rule.step(drifted(0.08));
    assert_eq!(rule.step(drifted(1.0)), [Seek(10.0), Speed(1.0)]);
}

#[test]
fn practising_at_half_speed_goes_along() {
    let mut rule = FollowRule::default();
    let slow = |by_sec| Moment { clock_speed: 0.5, ..drifted(by_sec) };
    assert_eq!(rule.step(slow(0.0)), [Speed(0.5)]);
    assert_eq!(rule.step(slow(0.1)), [Speed(0.49)]);
    assert_eq!(rule.step(slow(0.0)), [Speed(0.5)]);
}

#[test]
fn waits_while_the_stream_stalls() {
    let mut rule = FollowRule::default();
    assert_eq!(rule.step(Moment { state: MediaState::Buffering, ..drifted(-3.0) }), []);
    assert_eq!(rule.step(drifted(-3.0)), [Seek(10.0)]);
}

#[test]
fn an_ended_picture_is_left_alone() {
    let mut rule = FollowRule::default();
    for state in [MediaState::Idle, MediaState::Loading, MediaState::Ended, MediaState::Error] {
        assert_eq!(rule.step(Moment { state, ..drifted(-30.0) }), [], "{state:?}");
    }
}
