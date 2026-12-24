//! "Sing now", taking a start back, Undo, and moving in the queue, with two phones at once.

use serde_json::{Value, json};
use uk_http::reqwest::StatusCode;

use crate::party::{CLIENT, Party};

/// Ania sings "queen", then "duet" with microphone 3, then "toto".
async fn evening() -> Party {
    let party = Party::started().await;
    party.app.party.lock().unwrap().simulate_tv = true;
    let joined = json!({ "action": "join", "client": CLIENT, "name": "Ania" });
    assert_eq!(StatusCode::OK, party.sent("/api/singers", joined).await);
    for (song, singers) in [
        ("queen", json!([{ "name": "Ania" }])),
        ("duet", json!([{ "name": "Ania", "voice": 0 }, { "mic": 3, "voice": 1 }])),
        ("toto", json!([{ "name": "Ania" }])),
    ] {
        assert_eq!((StatusCode::OK, json!({ "id": song })), add(&party, song, singers, false).await);
    }
    party
}

async fn sent(party: &Party, path: &str, body: Value) -> (StatusCode, Value) {
    let answer = party.post(path, &body).send().await.unwrap();
    let status = answer.status();
    (status, answer.json().await.unwrap_or(Value::Null))
}

async fn add(party: &Party, song: &str, singers: Value, next: bool) -> (StatusCode, Value) {
    let body = json!({ "action": "add", "songId": song, "singers": singers, "next": next, "client": CLIENT });
    sent(party, "/api/queue", body).await
}

async fn remove(party: &Party, id: &str) -> (StatusCode, Value) {
    sent(party, "/api/queue", json!({ "action": "remove", "songId": id, "client": CLIENT })).await
}

async fn control(party: &Party, body: Value) -> (StatusCode, Value) {
    sent(party, "/api/control", body).await
}

fn refused(code: &str, (status, answer): (StatusCode, Value)) {
    assert_eq!((StatusCode::CONFLICT, &json!(false), &json!(code)), (status, &answer["ok"], &answer["code"]));
}

async fn queue(party: &Party) -> Vec<String> {
    let controls = party.json("/api/controls").await;
    controls["queue"].as_array().unwrap().iter().map(|song| song["id"].as_str().unwrap().to_owned()).collect()
}

#[tokio::test]
async fn undo_takes_out_what_was_added_and_twice_does_no_harm() {
    let party = evening().await;
    let (_, added) = add(&party, "abba", json!([{ "name": "Ania" }]), true).await;
    let id = added["id"].as_str().unwrap();
    assert_eq!(["abba", "queen", "duet", "toto"], queue(&party).await[..]);
    assert_eq!((StatusCode::OK, json!({ "removed": true })), remove(&party, id).await);
    assert_eq!((StatusCode::OK, json!({ "removed": false })), remove(&party, id).await);
    assert_eq!(["queen", "duet", "toto"], queue(&party).await[..]);

    // Somebody started it meanwhile
    control(&party, json!({ "action": "sing-now", "songId": "queen" })).await;
    assert_eq!((StatusCode::OK, json!({ "removed": false })), remove(&party, "queen").await);
    assert_eq!("countdown", party.json("/api/controls").await["playback"]);
    let bad = json!({ "action": "remove", "songId": "", "client": CLIENT });
    assert_eq!(StatusCode::BAD_REQUEST, party.sent("/api/queue", bad).await);
}

#[tokio::test]
async fn a_song_goes_to_the_top_or_in_front_of_another() {
    let party = evening().await;
    let to = |id: &str, before: Value| json!({ "action": "move-to", "songId": id, "before": before });
    for (body, after) in [
        (json!({ "action": "move-next", "songId": "toto" }), ["toto", "queen", "duet"]),
        (to("toto", json!("duet")), ["queen", "toto", "duet"]),
        (to("queen", Value::Null), ["toto", "duet", "queen"]),
        (to("duet", json!("duet")), ["toto", "duet", "queen"]),
    ] {
        assert_eq!(StatusCode::OK, control(&party, body.clone()).await.0, "{body}");
        assert_eq!(after, queue(&party).await[..], "{body}");
    }
    refused("transport.gone", control(&party, to("toto", json!("gone"))).await);
    refused("transport.gone", control(&party, json!({ "action": "move-next", "songId": "gone" })).await);
    assert_eq!(["toto", "duet", "queen"], queue(&party).await[..]);
}

#[tokio::test]
async fn sing_now_from_two_phones_starts_one_song() {
    let party = evening().await;
    let now = |id: &str| control(&party, json!({ "action": "sing-now", "songId": id }));
    let both = tokio::join!(now("duet"), now("toto"));
    let (won, lost) = if both.0.0 == StatusCode::OK { both } else { (both.1, both.0) };
    assert_eq!((StatusCode::OK, &json!(true)), (won.0, &won.1["ok"]));
    assert_eq!("1", won.1["start"]["id"]);
    assert!((1..=3000).contains(&won.1["start"]["cancelMs"].as_u64().unwrap()));
    refused("in_song", lost);
    assert_eq!(2, queue(&party).await.len());
    refused("transport.gone", {
        let party = evening().await;
        control(&party, json!({ "action": "sing-now", "songId": "gone" })).await
    });
}

#[tokio::test]
async fn a_start_is_taken_back_once_and_never_another_one() {
    let party = evening().await;
    let sing = json!({ "action": "sing-now", "songId": "duet" });
    let start = control(&party, sing).await.1["start"]["id"].clone();
    for path in ["/api/state", "/api/controls"] {
        assert_eq!(start, party.json(path).await["start"]["id"], "every phone sees it: {path}");
    }
    let controls = party.json("/api/controls").await;
    assert_eq!(json!({ "songId": "duet", "entryId": "duet" }), controls["onStage"]);

    // Two phones at once
    let cancel = || control(&party, json!({ "action": "cancel-start", "startId": start }));
    let both = tokio::join!(cancel(), cancel());
    assert_eq!((StatusCode::OK, StatusCode::OK), (both.0.0, both.1.0));
    assert_eq!(["duet", "queen", "toto"], queue(&party).await[..], "first, and once");
    let controls = party.json("/api/controls").await;
    assert_eq!((&json!("loaded"), &Value::Null), (&controls["playback"], &controls["start"]));
    assert_eq!(json!([{ "name": "Ania", "voice": 0 }, { "mic": 3, "voice": 1 }]), controls["singers"]["duet"]);
    assert!(party.app.party.lock().unwrap().numbers.is_empty(), "nothing was sung");

    // Started again: the late tap of a third phone is for the first start
    {
        let mut tv = party.app.party.lock().unwrap();
        (tv.simulate_tv, tv.counts_down) = (true, true);
    }
    assert_eq!("2", control(&party, json!({ "action": "play" })).await.1["start"]["id"]);
    assert_eq!(["queen", "toto"], queue(&party).await[..], "not sung a second time");
    assert_eq!(StatusCode::OK, cancel().await.0);
    assert_eq!("2", party.json("/api/state").await["start"]["id"], "it goes on");
    refused("too_late", control(&party, json!({ "action": "cancel-start", "startId": "7" })).await);
    assert_eq!(StatusCode::CONFLICT, control(&party, json!({ "action": "cancel-start" })).await.0);
}

#[tokio::test]
async fn the_state_says_how_long_nobody_sang_and_what_comes_after_this_song() {
    let party = evening().await;
    let state = party.json("/api/state").await;
    assert_eq!((&Value::Null, &Value::Null), (&state["idleSec"], &state["afterThis"]));
    party.app.party.lock().unwrap().idle_sec = Some(1500);
    assert_eq!(1500, party.json("/api/state").await["idleSec"]);

    control(&party, json!({ "action": "sing-now", "songId": "queen" })).await;
    let state = party.json("/api/state").await;
    assert_eq!(Value::Null, state["idleSec"]);
    let after = &state["afterThis"];
    assert_eq!((&json!("Ania"), &json!("Freddie Mercury")), (&after["takes"][0]["name"], &after["takes"][0]["voiceName"]));
    assert_eq!(json!(false), after["mayStart"]);
}
