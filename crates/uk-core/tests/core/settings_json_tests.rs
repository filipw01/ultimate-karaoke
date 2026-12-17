//! Not from C#: settings documents as Ultrastar DJ's `JsonSettingsStore` writes them (camelCase, enums by name, no nulls)
//! are read, and written the same way.

use std::fmt::Debug;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use uk_core::displays::{DisplayConfig, DisplayId, WindowMode, WindowPlacement};
use uk_core::players::{DjMicConfig, MicBinding, MicChannelSide, PlayerConfig};
use uk_core::queue::{SavedParty, SavedQueueEntry, SavedRequest};
use uk_core::songs::SongMark;

/// `document` reads as `value`, and `value` is written as `document`.
#[track_caller]
fn assert_document<T: Serialize + DeserializeOwned + PartialEq + Debug>(document: Value, value: T) {
    assert_eq!(value, serde_json::from_value(document.clone()).unwrap());
    assert_eq!(document, serde_json::to_value(value).unwrap());
}

#[test]
fn player() {
    assert_document(
        json!({
            "id": 2, "active": true, "color": "red", "mic": { "deviceId": "USB Mic", "channel": "Right" },
            "inputGain": 1.5, "threshold": 0.01, "mixGain": 0.5, "mixBoost": 1.0, "mixMuted": true, "calibrations": { "jbl": 312.5 },
        }),
        PlayerConfig {
            active: true,
            mic: Some(MicBinding::new("USB Mic", MicChannelSide::Right)),
            input_gain: 1.5,
            threshold: 0.01,
            mix_gain: 0.5,
            mix_muted: true,
            ..PlayerConfig::new(2).with_calibration("jbl", 312.5)
        },
    );
}

#[test]
fn player_of_an_older_version_gets_the_defaults() {
    let player: PlayerConfig = serde_json::from_value(json!({ "id": 3, "color": "green" })).unwrap();

    assert_eq!(PlayerConfig { active: false, ..PlayerConfig::new(3) }, player);
}

#[test]
fn dj_mic() {
    assert_document(json!({ "inputGain": 0.8, "threshold": 0.003, "volume": 0.8, "volumeBoost": 1.0 }), DjMicConfig::default());
}

#[test]
fn display() {
    assert_document(
        json!({
            "id": "Beamer2", "playerIds": [3, 4],
            "placement": {
                "x": 1920, "y": 0, "width": 1280.0, "height": 720.0, "mode": "FullScreen", "screen": "HDMI-1",
                "screenX": 1920, "screenY": 0,
            },
        }),
        DisplayConfig {
            placement: Some(WindowPlacement {
                x: 1920,
                y: 0,
                width: 1280.0,
                height: 720.0,
                mode: WindowMode::FullScreen,
                screen: Some("HDMI-1".into()),
                screen_x: 1920,
                screen_y: 0,
            }),
            ..DisplayConfig::new(DisplayId::Beamer2, vec![3, 4])
        },
    );
}

#[test]
fn party() {
    assert_document(
        json!({
            "queue": [{ "songId": "a::1" }, { "songId": "a::2", "guest": "Anna" }],
            "requests": [{ "songId": "usdb::7", "guest": "Reto", "at": "2026-10-06T22:00:00.123Z" }],
        }),
        SavedParty {
            queue: vec![
                SavedQueueEntry { song_id: "a::1".into(), guest: None },
                SavedQueueEntry { song_id: "a::2".into(), guest: Some("Anna".into()) },
            ],
            requests: vec![SavedRequest {
                song_id: "usdb::7".into(),
                guest: "Reto".into(),
                at: "2026-10-06T22:00:00.123Z".parse().unwrap(),
            }],
        },
    );
}

#[test]
fn song_mark() {
    assert_document(
        json!({
            "songId": "usdb::42", "artist": "The Police", "title": "Roxanne", "favourite": true, "broken": false,
            "note": "fixed GAP", "blacklisted": false,
        }),
        SongMark {
            song_id: "usdb::42".into(),
            artist: "The Police".into(),
            title: "Roxanne".into(),
            favourite: true,
            note: Some("fixed GAP".into()),
            ..SongMark::default()
        },
    );
}
