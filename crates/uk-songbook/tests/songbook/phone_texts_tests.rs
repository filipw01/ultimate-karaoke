//! Not from C#: `SongbookService.GuestTexts` has no tests there.

use std::fs;

use serde_json::Value;
use tempfile::TempDir;
use uk_songbook::LANGUAGES;

use crate::party::{Party, languages};

#[test]
fn every_language_file_is_offered() {
    let mut files: Vec<String> = fs::read_dir(languages())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_owned())
        .collect();
    files.sort();
    let mut offered = LANGUAGES.map(|(code, _)| code);
    offered.sort_unstable();

    assert_eq!(files, offered);
}

#[tokio::test]
async fn a_phone_gets_the_first_of_its_languages_the_app_has() {
    let party = Party::started().await;
    let cases = [
        ("?lang=de", "de"),
        ("?lang=de-CH,de,en", "de"),
        ("?lang=sv-SE,sv,PL;q=0.8,en;q=0.5", "pl"),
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
async fn guests_texts_come_with_and_without_their_prefix() {
    let party = Party::started().await;
    let german: Value = serde_json::from_slice(&fs::read(languages().join("de.json")).unwrap()).unwrap();

    let answer = party.json("/api/texts?lang=de").await;

    assert_eq!(german["guest.search"], answer["texts"]["search"]);
    assert_eq!(german["dj.title"], answer["texts"]["dj.title"]);
    assert_eq!(german["guest.search"], answer["texts"]["guest.search"], "the DJ page asks for it like this");
    assert_eq!(Value::Null, answer["texts"]["settings.language"], "not for phones");
    assert_eq!(serde_json::json!({ "code": "de", "name": "Deutsch" }), answer["languages"][1]);
}

#[test]
fn a_missing_text_is_english_and_a_damaged_file_no_language() {
    let folder = TempDir::new().unwrap();
    fs::write(folder.path().join("en.json"), r#"{"guest.a": "A", "guest.b": "B", "guest.c": "C"}"#).unwrap();
    fs::write(folder.path().join("de.json"), r#"{"guest.a": "Ä", "guest.b": " "}"#).unwrap();
    fs::write(folder.path().join("fr.json"), "{").unwrap();
    let texts = uk_songbook::PhoneTexts::read(folder.path());

    let german: Value = serde_json::from_slice(&texts.answer(Some("de"))).unwrap();
    let french: Value = serde_json::from_slice(&texts.answer(Some("fr"))).unwrap();

    let texts = ["a", "b", "c"].map(|key| german["texts"][key].as_str().unwrap());
    assert_eq!(["Ä", "B", "C"], texts);
    assert_eq!("en", french["lang"]);
    assert_eq!(2, french["languages"].as_array().unwrap().len());
}
