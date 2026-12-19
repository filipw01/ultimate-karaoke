//! Not from C#: a phone adds a song with its singers, directly (step S3, "who sings").

use serde_json::{Value, json};
use uk_core::players::{NextSinger, Who};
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

async fn add(party: &Party, song_id: &str, singers: Value, next: bool) -> (StatusCode, Value) {
    let body = json!({ "action": "add", "songId": song_id, "singers": singers, "next": next, "client": CLIENT });
    let answer = party.post("/api/queue", &body).send().await.unwrap();
    let status = answer.status();
    (status, answer.json().await.unwrap_or(Value::Null))
}

fn name(name: &str, voice: Option<usize>) -> NextSinger {
    NextSinger { who: Who::Name(name.to_owned()), voice }
}

#[tokio::test]
async fn a_song_goes_into_the_queue_with_its_singers_as_tonight_spells_them() {
    let party = evening().await;

    assert_eq!(StatusCode::OK, add(&party, "queen", json!([{ "name": "ania" }, { "name": "TOMEK" }]), true).await.0);

    let added = party.app.party.lock().unwrap().added.clone();
    assert_eq!(vec![("queen".to_owned(), vec![name("Ania", None), name("Tomek", None)], true)], added);
    let state = party.json(&format!("/api/state?client={CLIENT}")).await;
    assert_eq!("queen", state["queue"][0]["id"]);
}

#[tokio::test]
async fn a_duet_has_a_voice_for_everybody_and_a_microphone_may_sing_unnamed() {
    let party = evening().await;

    let singers = json!([{ "name": "Ania", "voice": 0 }, { "mic": 1, "voice": 1 }]);
    assert_eq!(StatusCode::OK, add(&party, "duet", singers, false).await.0);

    let added = party.app.party.lock().unwrap().added[0].clone();
    assert_eq!(vec![name("Ania", Some(0)), NextSinger { who: Who::Voice(1), voice: Some(1) }], added.1);
    assert!(!added.2, "at the end");
}

#[tokio::test]
async fn singers_that_do_not_fit_are_refused_with_a_code() {
    let party = evening().await;

    for (song, singers, code) in [
        ("queen", json!([{ "name": "Zosia" }]), "unknown_singer|Zosia"),
        ("queen", json!([{ "mic": 7 }]), "unknown_mic|7"),
        ("queen", json!([]), "singers"),
        ("queen", json!([{ "name": "Ania" }, { "name": "ania" }]), "singers"),
        ("queen", json!([{ "name": "Ania", "voice": 0 }]), "singers"),
        ("duet", json!([{ "name": "Ania" }]), "singers"),
        ("duet", json!([{ "name": "Ania", "voice": 2 }]), "singers"),
        ("queen", json!([{ "mic": 1 }, { "mic": 2 }, { "mic": 3 }, { "mic": 4 }, { "name": "Ania" }]), "singers"),
    ] {
        assert_eq!(
            (StatusCode::CONFLICT, json!({ "message": code })),
            add(&party, song, singers.clone(), false).await,
            "{singers}"
        );
    }
    assert!(party.app.party.lock().unwrap().added.is_empty());
}

#[tokio::test]
async fn four_singers_are_the_most_and_a_song_that_is_gone_is_not_found() {
    let party = evening().await;

    let four = json!([{ "name": "Ania" }, { "name": "Tomek" }, { "mic": 3 }, { "mic": 4 }]);
    assert_eq!(StatusCode::OK, add(&party, "queen", four, false).await.0);
    assert_eq!(StatusCode::NOT_FOUND, add(&party, "gone", json!([{ "name": "Ania" }]), false).await.0);
}

#[tokio::test]
async fn what_is_not_a_song_with_singers_is_a_bad_request() {
    let party = evening().await;

    for body in [
        json!({ "action": "add", "songId": "queen", "singers": [{ "name": "Ania", "mic": 1 }], "client": CLIENT }),
        json!({ "action": "add", "songId": "queen", "singers": [{}], "client": CLIENT }),
        json!({ "action": "add", "songId": "queen", "singers": [{ "who": "Ania" }], "client": CLIENT }),
        json!({ "action": "add", "songId": "", "singers": [{ "name": "Ania" }], "client": CLIENT }),
        json!({ "action": "add", "songId": "queen", "singers": [{ "name": "Ania" }] }),
        json!({ "action": "dance", "songId": "queen", "singers": [{ "name": "Ania" }], "client": CLIENT }),
    ] {
        assert_eq!(StatusCode::BAD_REQUEST, party.sent("/api/queue", body.clone()).await, "{body}");
    }
}

#[tokio::test]
async fn an_unassigned_entry_uses_the_last_performance_until_somebody_sings_again() {
    let party = evening().await;
    let last = [name("Tomek", Some(1)), name("Ania", Some(0))];
    party.app.party.lock().unwrap().singers.remember_sung(&last);
    assert_eq!(StatusCode::OK, add(&party, "queen", json!([{"name":"Ania"}]), false).await.0);
    assert_eq!(StatusCode::OK, add(&party, "duet", json!([]), false).await.0);
    let request = json!({"action":"add", "songId":"abba", "client":CLIENT});
    assert_eq!(StatusCode::OK, party.sent("/api/queue", request).await);
    let added = &party.app.party.lock().unwrap().added;
    assert_eq!(added[0].1, [name("Ania", None)]);
    assert_eq!(added[1].1, last);
    assert_eq!(added[2].1, [name("Tomek", None), name("Ania", None)]);
}
