//! The microphones on the phones (step S3): who holds which, Pass and Take, naming a voice, "Is this yours?".

use serde_json::{Value, json};
use uk_core::players::{MicCheck, NextSinger, Who, plan_mics};
use uk_http::reqwest::StatusCode;

use crate::party::{CLIENT, Party};

/// Ania joined from this phone, Tomek has no phone.
async fn evening() -> Party {
    let party = Party::started().await;
    let joined = json!({ "action": "join", "client": CLIENT, "name": "Ania" });
    assert_eq!(StatusCode::OK, party.sent("/api/singers", joined).await);
    assert_eq!(StatusCode::OK, party.sent("/api/singers", json!({ "action": "add", "name": "Tomek" })).await);
    party
}

async fn sent(party: &Party, body: Value) -> (StatusCode, Value) {
    let answer = party.post("/api/mics", &body).send().await.unwrap();
    let status = answer.status();
    (status, answer.json().await.unwrap_or(Value::Null))
}

async fn state(party: &Party) -> Value {
    party.json(&format!("/api/state?client={CLIENT}")).await
}

fn refused(code: &str) -> (StatusCode, Value) {
    (StatusCode::CONFLICT, json!({ "message": code }))
}

/// Mic 3 is held by somebody without a name.
fn unnamed_on_three(party: &Party) {
    let mics = &mut party.app.party.lock().unwrap().mics;
    mics.now[2].holder = Some(Who::Voice(3));
}

/// The next song's plan for Ania, and a voice in another microphone than hers: the TV swapped her. (planned, now)
fn ania_swapped(party: &Party) -> (i32, i32) {
    let mics = &mut party.app.party.lock().unwrap().mics;
    let plan = plan_mics(&[NextSinger { who: Who::Name("Ania".to_owned()), voice: None }], &mics.now);
    let planned = plan.takes[0].mic.unwrap();
    let other = (1..=3).find(|mic| *mic != planned).unwrap();
    let mut check = MicCheck::new(plan);
    check.voice_in(other);
    mics.next = Some(check);
    (planned, other)
}

#[tokio::test]
async fn every_phone_sees_the_four_microphones_with_their_names_colours_and_holders() {
    let party = evening().await;
    unnamed_on_three(&party);

    let state = state(&party).await;

    let mics = state["mics"].as_array().unwrap();
    assert_eq!(4, mics.len());
    assert_eq!(
        json!({ "mic": 1, "name": "Red, taped", "color": "red", "mark": "striped", "usable": true, "holder": null,
        "unnamedVoice": false, "singing": false, "phone": false, "mine": false, "of": null }),
        mics[0]
    );
    assert_eq!(Value::Null, mics[1]["name"], "the page words it");
    assert_eq!(json!(true), mics[2]["unnamedVoice"]);
    assert_eq!(json!(false), mics[3]["usable"], "switched off");
    assert_eq!(Value::Null, state["next"]);
    assert_eq!(Value::Null, state["askMine"]);
}

#[tokio::test]
async fn take_and_pass_change_who_holds_a_microphone() {
    let party = evening().await;

    assert_eq!(StatusCode::OK, sent(&party, json!({ "action": "take", "mic": 2, "name": "ania" })).await.0);
    assert_eq!("Ania", state(&party).await["mics"][1]["holder"], "as tonight spells her");

    let to_tomek = json!({ "action": "pass", "mic": 2, "to": { "name": "Tomek" } });
    assert_eq!(StatusCode::OK, sent(&party, to_tomek).await.0);
    assert_eq!(StatusCode::OK, sent(&party, json!({ "action": "take", "mic": 1, "name": "Ania" })).await.0);
    let mics = state(&party).await["mics"].clone();
    assert_eq!(("Ania", "Tomek"), (mics[0]["holder"].as_str().unwrap(), mics[1]["holder"].as_str().unwrap()));

    let to_a_voice = json!({ "action": "pass", "mic": 1, "to": { "mic": 1 } });
    assert_eq!(StatusCode::OK, sent(&party, to_a_voice).await.0);
    assert_eq!(json!(true), state(&party).await["mics"][0]["unnamedVoice"]);
}

#[tokio::test]
async fn a_microphone_switched_off_or_a_stranger_is_refused_with_a_code() {
    let party = evening().await;

    assert_eq!(refused("unknown_mic|4"), sent(&party, json!({ "action": "take", "mic": 4, "name": "Ania" })).await);
    assert_eq!(refused("unknown_mic|9"), sent(&party, json!({ "action": "take", "mic": 9, "name": "Ania" })).await);
    assert_eq!(refused("unknown_singer|Zosia"), sent(&party, json!({ "action": "take", "mic": 1, "name": "Zosia" })).await);
    let to_nowhere = json!({ "action": "pass", "mic": 1, "to": { "mic": 4 } });
    assert_eq!(refused("unknown_mic|4"), sent(&party, to_nowhere).await);
}

#[tokio::test]
async fn a_free_microphone_is_given_to_somebody_else_by_name() {
    let party = evening().await;

    // Somebody new, without a phone
    assert_eq!(StatusCode::OK, sent(&party, json!({ "action": "give", "mic": 1, "name": "Kasia" })).await.0);
    let one = state(&party).await;
    assert_eq!("Kasia", one["mics"][0]["holder"]);
    assert!(one["singers"].as_array().unwrap().contains(&json!({ "name": "Kasia", "hasPhone": false })));

    // Somebody of tonight, by their spelling; then they move to another one, and the first is free
    assert_eq!(StatusCode::OK, sent(&party, json!({ "action": "give", "mic": 2, "name": "ANIA" })).await.0);
    assert_eq!("Ania", state(&party).await["mics"][1]["holder"]);
    assert_eq!(StatusCode::OK, sent(&party, json!({ "action": "give", "mic": 3, "name": "Ania" })).await.0);
    let moved = state(&party).await;
    assert_eq!(json!([null, "Ania"]), json!([moved["mics"][1]["holder"], moved["mics"][2]["holder"]]));
    assert_eq!(3, moved["singers"].as_array().unwrap().len(), "nobody twice");

    // A held one goes to somebody new the same way
    assert_eq!(StatusCode::OK, sent(&party, json!({ "action": "give", "mic": 1, "name": "Ola" })).await.0);
    assert_eq!("Ola", state(&party).await["mics"][0]["holder"]);
}

#[tokio::test]
async fn a_microphone_is_not_given_to_a_refused_name_or_when_switched_off() {
    let party = evening().await;

    assert_eq!(refused("unknown_mic|4"), sent(&party, json!({ "action": "give", "mic": 4, "name": "Kasia" })).await);
    assert_eq!(refused("empty"), sent(&party, json!({ "action": "give", "mic": 1, "name": "  " })).await);
    assert_eq!(refused("mic_name"), sent(&party, json!({ "action": "give", "mic": 2, "name": "Red, taped" })).await);
    assert_eq!(StatusCode::BAD_REQUEST, sent(&party, json!({ "action": "give", "mic": 1 })).await.0);

    let after = state(&party).await;
    assert_eq!(2, after["singers"].as_array().unwrap().len());
    assert!(after["mics"].as_array().unwrap().iter().all(|mic| mic["holder"].is_null()));
}

#[tokio::test]
async fn a_voice_gets_a_name_and_a_new_name_joins_tonight_without_a_phone() {
    let party = evening().await;
    unnamed_on_three(&party);

    assert_eq!(StatusCode::OK, sent(&party, json!({ "action": "name", "mic": 3, "name": "Kasia" })).await.0);

    let state = state(&party).await;
    assert_eq!("Kasia", state["mics"][2]["holder"]);
    assert!(state["singers"].as_array().unwrap().contains(&json!({ "name": "Kasia", "hasPhone": false })));
    assert_eq!(refused("named"), sent(&party, json!({ "action": "name", "mic": 3, "name": "Ola" })).await);
}

#[tokio::test]
async fn naming_a_voice_as_somebody_of_tonight_takes_their_spelling_and_renames_the_plan() {
    let party = evening().await;
    unnamed_on_three(&party);
    {
        let mics = &mut party.app.party.lock().unwrap().mics;
        mics.next = Some(MicCheck::new(plan_mics(&[NextSinger { who: Who::Voice(3), voice: None }], &mics.now)));
    }

    assert_eq!(StatusCode::OK, sent(&party, json!({ "action": "name", "mic": 3, "name": "TOMEK" })).await.0);

    let state = state(&party).await;
    assert_eq!("Tomek", state["mics"][2]["holder"]);
    assert_eq!(
        json!({ "name": "Tomek", "voiceOf": null, "voice": null, "voiceName": null, "mic": 3, "from": null, "keeps": true, "heard": false }),
        state["next"]["takes"][0]
    );
    assert_eq!(2, state["singers"].as_array().unwrap().len(), "nobody new");
}

#[tokio::test]
async fn the_phone_of_a_swapped_singer_asks_and_yes_keeps_the_swap() {
    let party = evening().await;
    let (planned, now) = ania_swapped(&party);

    let asked = state(&party).await;
    assert_eq!(json!({ "planned": planned, "now": now }), asked["askMine"]);
    assert_eq!(json!(now), asked["next"]["takes"][0]["mic"]);
    let tomek = party.json("/api/state?client=fedcba9876543210").await;
    assert_eq!(Value::Null, tomek["askMine"], "only her phone asks");

    assert_eq!(StatusCode::OK, sent(&party, json!({ "action": "mine", "name": "Ania" })).await.0);

    let answered = state(&party).await;
    assert_eq!(Value::Null, answered["askMine"]);
    assert_eq!(json!(now), answered["next"]["takes"][0]["mic"]);
    assert_eq!(refused("no_swap"), sent(&party, json!({ "action": "mine", "name": "Ania" })).await);
}

#[tokio::test]
async fn no_takes_the_swap_back() {
    let party = evening().await;
    let (planned, _) = ania_swapped(&party);

    assert_eq!(StatusCode::OK, sent(&party, json!({ "action": "not_mine", "name": "Ania" })).await.0);

    let state = state(&party).await;
    assert_eq!(Value::Null, state["askMine"]);
    assert_eq!(
        (json!(planned), json!(false)),
        (state["next"]["takes"][0]["mic"].clone(), state["next"]["takes"][0]["heard"].clone())
    );
    assert_eq!(json!(false), state["next"]["mayStart"]);
}

#[tokio::test]
async fn what_is_not_a_microphone_command_is_a_bad_request() {
    let party = evening().await;

    for body in [
        json!({ "action": "take", "mic": 1 }),
        json!({ "action": "take", "mic": 1, "name": "" }),
        json!({ "action": "take", "mic": 1, "name": "x".repeat(201) }),
        json!({ "action": "pass", "mic": 1 }),
        json!({ "action": "pass", "mic": 1, "to": { "name": "Ania", "voice": 0 } }),
        json!({ "action": "pass", "mic": 1, "to": { "name": "Ania", "mic": 1 } }),
        json!({ "action": "drop", "mic": 1, "name": "Ania" }),
        json!({ "action": "mine" }),
    ] {
        assert_eq!(StatusCode::BAD_REQUEST, party.sent("/api/mics", body.clone()).await, "{body}");
    }
}

#[tokio::test]
async fn microphones_need_the_party_pin_when_it_is_on() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    let ania = json!({ "action": "add", "name": "Ania" });
    assert_eq!(StatusCode::OK, party.sent("/api/singers?pin=1234", ania).await);

    let take = json!({ "action": "take", "mic": 1, "name": "Ania" });
    assert_eq!(StatusCode::UNAUTHORIZED, party.sent("/api/mics", take.clone()).await);
    assert_eq!(StatusCode::OK, party.sent("/api/mics?pin=1234", take).await);
}

#[tokio::test]
async fn the_plan_names_the_chart_part_separately_from_an_unnamed_microphone() {
    let party = evening().await;
    {
        let mics = &mut party.app.party.lock().unwrap().mics;
        mics.voice_names = [None, Some("David Bowie, the lower voice".into())];
        let singers =
            [NextSinger { who: Who::Voice(3), voice: Some(1) }, NextSinger { who: Who::Name("Ania".into()), voice: Some(0) }];
        mics.next = Some(MicCheck::new(plan_mics(&singers, &mics.now)));
    }
    let takes = &state(&party).await["next"]["takes"];
    assert_eq!(3, takes[0]["voiceOf"]);
    assert_eq!("David Bowie, the lower voice", takes[0]["voiceName"]);
    assert_eq!(0, takes[1]["voice"]);
    assert!(takes[1]["voiceName"].is_null());
}
