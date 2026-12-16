use uk_core::players::PlayerConfig;

const JBL: &str = "wasapi/{jbl}|0";
const LAPTOP: &str = "wasapi/{laptop}|0";

#[test]
fn each_output_keeps_its_own_calibration() {
    // Calibrated on the Bluetooth speaker, then on the laptop speakers: switching back finds the first one again.
    let p = PlayerConfig::new(1).with_calibration(JBL, 368.0).with_calibration(LAPTOP, 130.0);

    assert_eq!(Some(368.0), p.calibration_for(JBL));
    assert_eq!(Some(130.0), p.calibration_for(LAPTOP));
    assert_eq!(None, p.calibration_for("wasapi/{tv}|0"));
}

#[test]
fn recalibrating_replaces_that_outputs_value_only() {
    let p = PlayerConfig::new(1).with_calibration(JBL, 368.0).with_calibration(LAPTOP, 130.0).with_calibration(JBL, 300.0);

    assert_eq!(Some(300.0), p.calibration_for(JBL));
    assert_eq!(Some(130.0), p.calibration_for(LAPTOP));
}

#[test]
fn old_settings_one_calibration_move_to_its_output() {
    // Settings written before calibrations were kept per output (an installed app being updated).
    let old =
        PlayerConfig { calibrated_total_ms: Some(368.0), calibration_output_key: Some(JBL.to_owned()), ..PlayerConfig::new(1) };

    let migrated = old.migrated();

    assert_eq!(Some(368.0), migrated.calibration_for(JBL));
    assert_eq!(None, migrated.calibrated_total_ms);
    assert_eq!(None, migrated.calibration_output_key);
}

#[test]
fn old_settings_never_calibrated_stay_empty() {
    assert!(PlayerConfig::new(1).migrated().calibrations.is_empty());
}

#[test]
fn old_settings_file_reads_and_migrates() {
    // The exact shape of a players.json entry from Ultrastar DJ 0.2.0-beta.2.
    let json = r#"{ "id": 1, "color": "blue", "calibratedTotalMs": 368, "calibrationOutputKey": "wasapi/{jbl}|0" }"#;
    let read: PlayerConfig = serde_json::from_str(json).unwrap();

    assert_eq!(Some(368.0), read.migrated().calibration_for(JBL));
}
