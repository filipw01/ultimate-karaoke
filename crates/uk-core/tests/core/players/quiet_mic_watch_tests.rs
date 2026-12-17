use uk_core::players::QuietMicHint::{self, None, RaiseGain, RaiseMix};
use uk_core::players::{QuietMicWatch, mix_scale};

struct Mic {
    watch: QuietMicWatch,
    now_sec: f64,
    mix: f64,
    muted: bool,
}

impl Mic {
    fn new() -> Self {
        Self { watch: QuietMicWatch::default(), now_sec: 100.0, mix: 1.0, muted: false }
    }

    fn sings(&mut self, sec: f64, level_db: f64) -> Vec<QuietMicHint> {
        self.run(sec, level_db, false)
    }

    fn is_silent(&mut self, sec: f64) -> Vec<QuietMicHint> {
        self.run(sec, -80.0, true)
    }

    /// At meter rate; every hint on the way.
    fn run(&mut self, sec: f64, level_db: f64, gated: bool) -> Vec<QuietMicHint> {
        let mut seen = vec![];
        for _ in 0..(sec / 0.05).round() as usize {
            seen.push(self.watch.update(self.now_sec, 10f64.powf(level_db / 20.0), gated, self.mix, self.muted));
            self.now_sec += 0.05;
        }

        seen
    }
}

fn all(hints: &[QuietMicHint], expected: QuietMicHint) -> bool {
    !hints.is_empty() && hints.iter().all(|hint| *hint == expected)
}

#[test]
fn gain_turned_far_down_says_raise_mix_and_stops_once_raised() {
    let mut mic = Mic::new();
    assert_eq!(Some(&RaiseMix), mic.sings(2.0, -50.0).last());
    mic.mix = mix_scale::to_gain(1.0);
    assert_eq!(vec![None], mic.sings(0.05, -50.0));
}

#[test]
fn normal_voice_says_nothing() {
    let mut mic = Mic { mix: 0.8, ..Mic::new() };
    assert!(all(&mic.sings(10.0, -20.0), None));
}

#[test]
fn one_cough_says_nothing() {
    assert!(all(&Mic::new().sings(0.5, -50.0), None));
}

#[test]
fn muted_or_mix_at_zero_is_meant_to_be_silent() {
    let mut mic = Mic::new();
    mic.sings(2.0, -50.0);
    mic.muted = true;
    assert!(all(&mic.sings(2.0, -50.0), None));
    (mic.muted, mic.mix) = (false, 0.0);
    assert!(all(&mic.sings(2.0, -50.0), None));
}

#[test]
fn between_words_it_stays_after_a_long_silence_it_goes() {
    let mut mic = Mic::new();
    mic.sings(2.0, -50.0);
    for word in 0..5 {
        assert!(all(&mic.is_silent(3.0), RaiseMix));
        assert!(all(&mic.sings(0.5, -48.0 - f64::from(word % 2 * 6)), RaiseMix));
    }

    assert_eq!(Some(&None), mic.is_silent(11.0).last());
}

#[test]
fn loud_once_soft_words_after_it_say_nothing() {
    let mut mic = Mic::new();
    mic.sings(2.0, -25.0);
    assert!(all(&mic.sings(2.0, -40.0), None));
}

#[test]
fn around_the_limit_no_flicker() {
    let mut mic = Mic::new();
    mic.sings(2.0, -36.0);
    assert!(all(&mic.sings(1.0, -33.0), RaiseMix));
    assert_eq!(Some(&None), mic.sings(1.0, -30.0).last());
    assert!(all(&mic.sings(0.6, -33.0), None));
}

#[test]
fn more_than_mix_can_give_says_raise_gain() {
    let mut mic = Mic { mix: mix_scale::max_gain(), ..Mic::new() };
    assert_eq!(Some(&RaiseGain), mic.sings(2.0, -65.0).last());
}
