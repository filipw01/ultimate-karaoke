use std::collections::HashMap;
use std::path::Path;

use regex::Regex;
use serde_json::{Value, json};
use uk_core::game::{DuetChoice, LyricsHiding};
use uk_core::players::mix_scale;
use uk_songbook::{ControlAction, GameCommand, PhoneRefused};

use crate::party::languages;

fn parse(sent: Value) -> Result<GameCommand, PhoneRefused> {
    serde_json::from_value::<ControlAction>(sent).unwrap().try_into()
}

#[test]
fn values_are_taken_in_their_range() {
    assert_eq!(Ok(GameCommand::SetSpeed(0.5)), parse(json!({ "action": "speed", "value": 0.5 })));
    assert_eq!(
        Ok(GameCommand::SetLyricsHiding(LyricsHiding::AllButFirstWord)),
        parse(json!({ "action": "lyrics-hiding", "value": 4 }))
    );
    assert_eq!(Ok(GameCommand::SetSpeedRound(false)), parse(json!({ "action": "speed-round", "enabled": false })));
    assert_eq!(
        Ok(GameCommand::SetMicGain { player_id: 2, gain: mix_scale::to_gain(0.4) }),
        parse(json!({ "action": "mic-mix", "playerId": 2, "value": 0.4 }))
    );
    assert_eq!(Ok(GameCommand::SeekTo(61.5)), parse(json!({ "action": "seek-to", "value": 61.5 })));
    assert_eq!(Ok(GameCommand::LoadNext { confirm_blacklisted: false }), parse(json!({ "action": " Load-Next " })));

    let refused = [
        json!({}),
        json!({ "action": "explode" }),
        json!({ "action": "load" }),
        json!({ "action": "load", "songId": " " }),
        json!({ "action": "speed", "value": 2.1 }),
        json!({ "action": "volume", "value": -0.1 }),
        json!({ "action": "vocals-gain" }),
        json!({ "action": "lyrics-hiding", "value": 6 }),
        json!({ "action": "lyrics-hiding", "value": 1.5 }),
        json!({ "action": "lyrics-hiding", "value": -1 }),
        json!({ "action": "speed-round" }),
        json!({ "action": "session-start" }),
        json!({ "action": "players", "playerIds": [1] }),
        json!({ "action": "seek-to" }),
        json!({ "action": "mic-mix", "value": 0.5 }),
        json!({ "action": "mic-mix", "playerId": 1, "value": 1.1 }),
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

    assert_eq!(Ok(GameCommand::SetDuetVoices(DuetChoice::one_each(2, 1))), voices(json!([2]), json!([1])));
    assert_eq!(Ok(GameCommand::SetDuetVoices(DuetChoice::solo(3))), voices(json!([]), json!([3])), "sings both");
    for (voice1, voice2) in [(json!([]), json!([])), (json!([1, 2]), json!([2])), (json!(null), json!([1]))] {
        assert!(voices(voice1, voice2).is_err());
    }
}

#[test]
fn the_texts_are_those_of_the_language_files() {
    let english: HashMap<String, String> = serde_json::from_slice(&std::fs::read(languages().join("en.json")).unwrap()).unwrap();
    let call = Regex::new(r#"(?:refused|gain|Self::new|text::get|text::format)\(\s*"([^"]+)",\s*"([^"]+)""#).unwrap();
    let mut found = 0;
    for file in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|kind| kind != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(path).unwrap();
        for text in call.captures_iter(&source) {
            assert_eq!(Some(&text[2]), english.get(&text[1]).map(String::as_str), "{}", &text[1]);
            found += 1;
        }
    }
    assert!(found >= 12, "only {found} texts found");
}
