//! Not from C#: `SongbookService.GuestTexts` has no tests there.

use std::fs;

use serde_json::Value;
use tempfile::TempDir;
use uk_songbook::LANGUAGES;

use crate::party::{Party, languages};

#[test]
fn english_and_polish_are_offered() {
    assert_eq!([("en", "English"), ("pl", "Polski")], LANGUAGES);
    for (code, _) in LANGUAGES {
        assert!(languages().join(format!("{code}.json")).is_file(), "{code}");
    }
}

#[tokio::test]
async fn a_phone_gets_the_first_of_its_languages_the_app_has() {
    let party = Party::started().await;
    let cases = [
        ("?lang=pl", "pl"),
        ("?lang=pl-PL,pl,en", "pl"),
        ("?lang=sv-SE,sv,PL;q=0.8,en;q=0.5", "pl"),
        // Chosen when there were more languages; the phone remembers it.
        ("?lang=de", "en"),
        ("?lang=sv", "en"),
        ("?lang=", "en"),
        ("", "en"),
    ];
    for (query, code) in cases {
        let answer = party.json(&format!("/api/texts{query}")).await;
        assert_eq!(code, answer["lang"], "{query}");
        assert_eq!(LANGUAGES.len(), answer["languages"].as_array().unwrap().len());
    }
}

#[tokio::test]
async fn transport_refusals_keep_their_full_keys() {
    let party = Party::started().await;
    let polish: Value = serde_json::from_slice(&fs::read(languages().join("pl.json")).unwrap()).unwrap();

    let answer = party.json("/api/texts?lang=pl").await;

    assert!(answer["texts"].get("gone").is_none());
    assert!(polish["transport.speed_round_controls_speed"].is_string());
    assert_eq!(polish["transport.speed_round_controls_speed"], answer["texts"]["transport.speed_round_controls_speed"]);
    assert_eq!(polish["transport.gone"], answer["texts"]["transport.gone"]);
    assert_eq!(Value::Null, answer["texts"]["settings.language"], "not for phones");
    assert_eq!(serde_json::json!({ "code": "pl", "name": "Polski" }), answer["languages"][1]);
}

#[test]
fn a_missing_text_is_english_and_a_damaged_file_no_language() {
    let read = |polish: &str| {
        let folder = TempDir::new().unwrap();
        fs::write(folder.path().join("en.json"), r#"{"transport.a": "A", "transport.b": "B", "transport.c": "C"}"#).unwrap();
        fs::write(folder.path().join("pl.json"), polish).unwrap();
        let answer = uk_songbook::PhoneTexts::read(folder.path()).answer(Some("pl"));
        serde_json::from_slice::<Value>(&answer).unwrap()
    };

    let polish = read(r#"{"transport.a": "Ą", "transport.b": " "}"#);
    assert_eq!(["Ą", "B", "C"], ["transport.a", "transport.b", "transport.c"].map(|key| polish["texts"][key].as_str().unwrap()));
    assert_eq!(2, polish["languages"].as_array().unwrap().len());

    let damaged = read("{");
    assert_eq!("en", damaged["lang"]);
    assert_eq!(1, damaged["languages"].as_array().unwrap().len());
}
