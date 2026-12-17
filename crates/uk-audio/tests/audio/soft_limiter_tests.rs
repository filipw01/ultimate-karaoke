//! Port of `SoftLimiterTests.cs`.

use uk_audio::dsp::SoftLimiter;

#[test]
fn below_the_knee_changes_nothing() {
    let mut limiter = SoftLimiter::new(48000.0);
    for i in 0..48000 {
        let x = 0.69 * (i as f32 * 0.05).sin();
        assert_eq!(x, limiter.process(x));
    }
}

#[test]
fn louder_is_turned_down_never_over_the_ceiling_and_recovers() {
    let mut limiter = SoftLimiter::new(48000.0);
    let highest = (0..4800).map(|i| limiter.process(50.0 * (i as f32 * 0.05).sin()).abs()).fold(0.0, f32::max);
    assert!((0.85..=SoftLimiter::CEILING + 1e-6).contains(&highest), "{highest}");

    for _ in 0..48000 {
        limiter.process(0.0);
    }
    assert_eq!(0.5, limiter.process(0.5));
}

#[test]
fn broken_samples_are_silent_and_forgotten() {
    let mut limiter = SoftLimiter::new(48000.0);
    assert_eq!(0.0, limiter.process(f32::NAN));
    assert_eq!(0.0, limiter.process(f32::INFINITY));
    assert_eq!(0.5, limiter.process(0.5));
}
