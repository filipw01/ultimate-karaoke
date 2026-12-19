//! Not from C#: `SongbookService.RunDjActionAsync` has no tests there.

use std::collections::HashMap;
use std::path::Path;

use regex::Regex;
use serde_json::{Value, json};
use uk_core::game::{Difficulty, DuetChoice, LyricsHiding};
use uk_core::players::mix_scale;
use uk_songbook::{DjAction, DjCommand, DjRefused};

use crate::party::languages;

fn parse(sent: Value) -> Result<DjCommand, DjRefused> {
    serde_json::from_value::<DjAction>(sent).unwrap().try_into()
}

#[test]
fn values_are_taken_in_their_range() {
    assert_eq!(Ok(DjCommand::SetSpeed(0.5)), parse(json!({ "action": "speed", "value": 0.5 })));
    assert_eq!(Ok(DjCommand::SetGameGain(1.0)), parse(json!({ "action": "gain", "value": 1 })));
    assert_eq!(
        Ok(DjCommand::SetLyricsHiding(LyricsHiding::AllButFirstWord)),
        parse(json!({ "action": "lyrics-hiding", "value": 4 }))
    );
    assert_eq!(Ok(DjCommand::SetSpeedRound(false)), parse(json!({ "action": "speed-round", "enabled": false })));
    assert_eq!(
        Ok(DjCommand::SetDifficulty { player_id: 2, difficulty: Difficulty::Hard }),
        parse(json!({ "action": "difficulty", "playerId": 2, "difficulty": "Hard" }))
    );
    assert_eq!(
        Ok(DjCommand::SetMicGain { player_id: 2, gain: mix_scale::to_gain(0.4) }),
        parse(json!({ "action": "mic-mix", "playerId": 2, "value": 0.4 }))
    );
    let name = |name: &str| name.to_owned();
    assert_eq!(
        Ok(DjCommand::StartSession { name: name(" Birthday ") }),
        parse(json!({ "action": "session-start", "name": " Birthday " }))
    );
    assert_eq!(Ok(DjCommand::StartSession { name: name("") }), parse(json!({ "action": "session-start" })));
    assert_eq!(Ok(DjCommand::EndSession), parse(json!({ "action": "session-end" })));
    assert_eq!(
        Ok(DjCommand::SetSingerName { player_id: 4, name: name("Anna") }),
        parse(json!({ "action": "singer-name", "playerId": 4, "name": "Anna" }))
    );
    assert_eq!(Ok(DjCommand::SkipTo(61.5)), parse(json!({ "action": "seek", "value": 61.5 })));
    assert_eq!(Ok(DjCommand::SetPlayers(vec![])), parse(json!({ "action": "players", "playerIds": [] })));
    assert_eq!(Ok(DjCommand::LoadNext { confirm_blacklisted: false }), parse(json!({ "action": " Load-Next " })));

    let refused = [
        json!({}),
        json!({ "action": "explode" }),
        json!({ "action": "load" }),
        json!({ "action": "load", "songId": " " }),
        json!({ "action": "speed", "value": 2.1 }),
        json!({ "action": "gain", "value": -0.1 }),
        json!({ "action": "vocals-gain" }),
        json!({ "action": "lyrics-hiding", "value": 6 }),
        json!({ "action": "lyrics-hiding", "value": 1.5 }),
        json!({ "action": "lyrics-hiding", "value": -1 }),
        json!({ "action": "speed-round" }),
        json!({ "action": "difficulty", "playerId": 1, "difficulty": "Brutal" }),
        json!({ "action": "difficulty", "difficulty": "Easy" }),
        json!({ "action": "seek" }),
        json!({ "action": "mic-mix", "value": 0.5 }),
        json!({ "action": "mic-mix", "playerId": 1, "value": 1.1 }),
        json!({ "action": "singer-name", "name": "Anna" }),
        json!({ "action": "singer-name", "playerId": 5, "name": "Anna" }),
        json!({ "action": "mic-mute", "playerId": 1 }),
        json!({ "action": "players", "playerIds": [1, 2, 3, 4, 5] }),
        json!({ "action": "accept-request" }),
    ];
    for sent in refused {
        assert!(!parse(sent.clone()).unwrap_err().code.is_empty(), "{sent}");
    }
}

#[test]
fn duet_voices_need_somebody_and_nobody_twice() {
    let voices = |voice1: Value, voice2: Value| {
        parse(json!({ "action": "duet-voices", "voice1PlayerIds": voice1, "voice2PlayerIds": voice2 }))
    };

    assert_eq!(Ok(DjCommand::SetDuetVoices(DuetChoice::one_each(2, 1))), voices(json!([2]), json!([1])));
    assert_eq!(Ok(DjCommand::SetDuetVoices(DuetChoice::solo(3))), voices(json!([]), json!([3])), "sings both");
    for (voice1, voice2) in [(json!([]), json!([])), (json!([1, 2]), json!([2])), (json!(null), json!([1]))] {
        assert!(voices(voice1, voice2).is_err());
    }
}

#[test]
fn the_texts_are_those_of_the_language_files() {
    let english: HashMap<String, String> = serde_json::from_slice(&std::fs::read(languages().join("en.json")).unwrap()).unwrap();
    let call = Regex::new(r#"(?:refused|gain|text::get|text::format)\(\s*"([^"]+)",\s*"([^"]+)""#).unwrap();
    let mut found = 0;
    for file in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap() {
        let source = std::fs::read_to_string(file.unwrap().path()).unwrap();
        for text in call.captures_iter(&source) {
            assert_eq!(Some(&text[2]), english.get(&text[1]).map(String::as_str), "{}", &text[1]);
            found += 1;
        }
    }
    assert!(found >= 16, "only {found} texts found");
}
