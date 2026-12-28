use phone_mic::placer::{OUT_RATE, Placer};
use phone_mic::sim::{Case, Outcome, drift, quantile, run};
use phone_mic::wifi::Wifi;

fn case() -> Case {
    Case {
        wifi: Wifi::Ordinary,
        seconds: 300.0,
        converter_ppm: 0.0,
        clock_ppm: 0.0,
        delay_ms: 150.0,
        lose: 0.0,
        pauses: vec![],
        interruption: None,
        seed: 1,
    }
}

fn worst(outcome: &Outcome) -> f64 {
    outcome.errors.iter().fold(0.0, |worst, e| worst.max(e.abs()))
}

#[test]
fn a_song_is_placed_within_twenty_ms_whatever_the_clocks_do() {
    for (converter_ppm, clock_ppm, seed) in [(0.0, 0.0, 1), (200.0, 0.0, 2), (-200.0, 50.0, 3), (100.0, -100.0, 4)] {
        let outcome = run(&Case { converter_ppm, clock_ppm, seed, ..case() });
        let off: Vec<f64> = outcome.errors.iter().map(|e| e.abs()).collect();
        assert!(quantile(&off, 0.99) < 20.0, "{converter_ppm} {clock_ppm}: {}", quantile(&off, 0.99));
        assert!(drift(&outcome.errors).abs() < 3.0, "{converter_ppm} {clock_ppm}: {}", drift(&outcome.errors));
    }
}

#[test]
fn lost_blocks_are_silence_and_move_nothing() {
    let (whole, holed) = (run(&case()), run(&Case { lose: 0.05, ..case() }));
    assert!(holed.silent_share > 0.03 && holed.silent_share < 0.08, "{}", holed.silent_share);
    assert!(worst(&holed) < 20.0, "{}", worst(&holed));
    assert!(worst(&whole) < 20.0, "{}", worst(&whole));
}

#[test]
fn after_two_seconds_without_wifi_the_rest_is_where_it_was() {
    let outcome = run(&Case { pauses: vec![(100_000.0, 2_000.0)], ..case() });
    let after: Vec<f64> = outcome.errors.iter().zip(&outcome.times).filter(|(_, t)| **t > 102_500.0).map(|(e, _)| *e).collect();
    assert!(after.iter().all(|e| e.abs() < 20.0));
    assert!(outcome.silent_share < 0.012, "{}", outcome.silent_share);
}

#[test]
fn a_phone_that_stopped_recording_is_placed_anew() {
    let outcome = run(&Case { interruption: Some((100_000.0, 5_000.0)), ..case() });
    assert!(outcome.stats.steps >= 1);
    let after: Vec<f64> = outcome.errors.iter().zip(&outcome.times).filter(|(_, t)| **t > 107_000.0).map(|(e, _)| *e).collect();
    assert!(!after.is_empty() && after.iter().all(|e| e.abs() < 20.0));
}

#[test]
fn a_new_recording_counts_from_nought_again() {
    let mut placer = Placer::new(OUT_RATE);
    let mut out = [0f32; 480];
    for n in 0..5 {
        placer.sync(1000.0 + f64::from(n), 1000.0 + f64::from(n), 1000.0 + f64::from(n));
    }
    placer.block(1, 48_000, 2000.0, [0.5f32; 960].into_iter());
    placer.render(1985.0, &mut out);
    assert!((out[100] - 0.5).abs() < 1e-6);
    placer.block(2, 0, 3020.0, [0.25f32; 960].into_iter());
    placer.render(3005.0, &mut out);
    assert!((out[100] - 0.25).abs() < 1e-6);
    // One of the recording before is no longer wanted.
    placer.block(1, 48_960, 3040.0, [0.5f32; 960].into_iter());
    assert_eq!(placer.stats.blocks, 2);
}

#[test]
fn nothing_is_silence_before_the_clocks_are_known() {
    let mut placer = Placer::new(44_100.0);
    let mut out = [1f32; 480];
    placer.block(1, 0, 20.0, [0.5f32; 882].into_iter());
    placer.render(0.0, &mut out);
    assert!(out.iter().all(|s| *s == 0.0));
}

#[test]
fn ten_ms_that_the_browser_puts_in_do_not_stay() {
    let outcome = run(&Case { interruption: Some((100_000.0, -10.0)), ..case() });
    assert!(outcome.stats.steps >= 1);
    let after: Vec<f64> =
        outcome.errors.iter().zip(&outcome.times).filter(|(_, t)| **t > 101_000.0).map(|(e, _)| e.abs()).collect();
    assert!(quantile(&after, 0.99) < 3.0, "{}", quantile(&after, 0.99));
}
