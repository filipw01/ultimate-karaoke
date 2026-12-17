use crate::assert_close;
use uk_core::players::{DjMicConfig, PlayerConfig, input_gain_scale, mix_scale};

#[test]
fn to_gain() {
    for (knob, expected) in [
        (0.0, 0.0),
        (0.3, 0.5),
        (mix_scale::DEFAULT_KNOB, 0.8),
        (0.588, 1.0), // close to 100 %: exactly 100 %
        (0.6, 1.0),
        (0.612, 1.0),
        (1.0, 31.62), // +30 dB
        (7.0, 31.62),
    ] {
        assert_close(expected, mix_scale::to_gain(knob), 2);
    }
}

#[test]
fn scale_rises_all_along_and_goes_back_to_the_same_place() {
    for percent in 0..=100 {
        let gain = f64::from(percent) / 100.0;
        let expected = if gain > 0.97 { 1.0 } else { gain };
        assert_close(expected, mix_scale::to_gain(mix_scale::to_knob(gain)), 6);
    }

    let gains: Vec<f64> = (0..=200).map(|i| mix_scale::to_gain(f64::from(i) * 0.005)).collect();
    assert!(gains.is_sorted());

    for half_db in 3..=60 {
        let gain = 10f64.powf(f64::from(half_db) / 2.0 / 20.0);
        assert_close(gain, mix_scale::to_gain(mix_scale::to_knob(gain)), 6);
    }
}

#[test]
fn thirty_db_up_makes_up_for_the_gain_turned_down() {
    assert_close(1.0, input_gain_scale::to_gain(-30.0) * mix_scale::max_gain(), 6);
}

#[test]
fn settings_of_older_versions_keep_their_loudness() {
    for (json, expected) in [
        (r#"{"id":1,"color":"blue","mixGain":0.55}"#, 0.55),
        (r#"{"id":1,"color":"blue","mixGain":1}"#, 1.0),
        (r#"{"id":1,"color":"blue","mixGain":1.8}"#, 1.0), // very old settings: long played as 100 %
        (r#"{"id":1,"color":"blue"}"#, 0.8),
    ] {
        assert_eq!(expected, serde_json::from_str::<PlayerConfig>(json).unwrap().mix());
    }
}

#[test]
fn saved_older_versions_read_hundred_percent_this_one_the_whole() {
    let player = || PlayerConfig::new(1);
    let json = serde_json::to_string(&player().with_mix(10.0)).unwrap();

    assert!(json.contains(r#""mixGain":1.0,"#), "{json}");
    assert_eq!(10.0, serde_json::from_str::<PlayerConfig>(&json).unwrap().mix());
    assert_eq!(0.4, player().with_mix(10.0).with_mix(0.4).mix());
    assert_close(mix_scale::max_gain(), player().with_mix(500.0).mix(), 3);
    assert_eq!(10.0, DjMicConfig::default().with_mix(10.0).mix());
    assert_eq!(0.8, DjMicConfig::default().mix());
}
