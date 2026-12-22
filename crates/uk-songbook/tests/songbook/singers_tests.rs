//! Not from C#: tonight's singers from the phones (D22, step S3 of the plan).

use serde_json::{Value, json};
use uk_http::reqwest::StatusCode;

use crate::party::{CLIENT, Party};

const OTHER: &str = "fedcba9876543210";

async fn change(party: &Party, body: Value) -> (StatusCode, Value) {
    let answer = party.post("/api/singers?pin=1234", &body).send().await.unwrap();
    let status = answer.status();
    (status, answer.json().await.unwrap_or(Value::Null))
}

async fn state(party: &Party, client: &str) -> Value {
    party.json(&format!("/api/state?pin=1234&client={client}")).await
}

#[tokio::test]
async fn a_phone_joins_with_a_name_and_sees_itself_among_the_singers() {
    let party = Party::started().await;

    let joined = change(&party, json!({ "action": "join", "client": CLIENT, "name": "  Ania " })).await;

    assert_eq!((StatusCode::OK, json!({ "name": "Ania" })), joined);
    let mine = state(&party, CLIENT).await;
    assert_eq!((json!("Ania"), json!([{ "name": "Ania", "hasPhone": true }])), (mine["me"].clone(), mine["singers"].clone()));
    assert_eq!(Value::Null, state(&party, OTHER).await["me"], "another phone is not Ania");
}

#[tokio::test]
async fn a_second_join_renames_the_phone_and_never_shows_its_id() {
    let party = Party::started().await;
    change(&party, json!({ "action": "join", "client": CLIENT, "name": "Ania" })).await;

    change(&party, json!({ "action": "join", "client": CLIENT, "name": "Anna" })).await;

    let seen = state(&party, OTHER).await;
    assert_eq!(json!([{ "name": "Anna", "hasPhone": true }]), seen["singers"]);
    assert!(!seen.to_string().contains(CLIENT));
}

#[tokio::test]
async fn a_name_is_refused_with_a_code_the_page_words() {
    let party = Party::started().await;
    change(&party, json!({ "action": "join", "client": CLIENT, "name": "Ania" })).await;

    for (name, code) in [("ANIA", "taken"), ("   ", "empty"), ("red, TAPED", "mic_name"), ("Microphone 2", "mic_name")] {
        let refused = change(&party, json!({ "action": "join", "client": OTHER, "name": name })).await;
        assert_eq!((StatusCode::CONFLICT, json!({ "message": code })), refused, "{name}");
    }
    assert_eq!(Value::Null, state(&party, OTHER).await["me"]);
}

#[tokio::test]
async fn any_phone_adds_renames_and_removes_somebody_without_a_phone() {
    let party = Party::started().await;
    change(&party, json!({ "action": "join", "client": CLIENT, "name": "Ola" })).await;

    assert_eq!(StatusCode::OK, change(&party, json!({ "action": "add", "name": "Tomek" })).await.0);
    assert_eq!(StatusCode::OK, change(&party, json!({ "action": "rename", "name": "tomek", "new": "Tomasz" })).await.0);
    let singers = state(&party, OTHER).await["singers"].clone();
    assert_eq!(json!([{ "name": "Ola", "hasPhone": true }, { "name": "Tomasz", "hasPhone": false }]), singers);

    assert_eq!(
        (StatusCode::OK, json!({ "name": "Tomasz" })),
        change(&party, json!({ "action": "remove", "name": "TOMASZ" })).await
    );
    let gone = change(&party, json!({ "action": "remove", "name": "Tomasz" })).await;
    assert_eq!((StatusCode::CONFLICT, json!({ "message": "unknown" })), gone);
    assert_eq!(1, state(&party, OTHER).await["singers"].as_array().unwrap().len());
}

#[tokio::test]
async fn what_is_not_a_change_is_a_bad_request() {
    let party = Party::started().await;

    for body in [
        json!({ "action": "join", "client": "short", "name": "Ania" }),
        json!({ "action": "join", "name": "Ania" }),
        json!({ "action": "rename", "new": "Ania" }),
        json!({ "action": "remove" }),
        json!({ "action": "dance", "name": "Ania" }),
        json!({ "action": "add", "name": "x".repeat(201) }),
    ] {
        assert_eq!(StatusCode::BAD_REQUEST, change(&party, body.clone()).await.0, "{body}");
    }
}

#[tokio::test]
async fn singers_need_the_party_pin_when_it_is_on() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    let ania = json!({ "action": "add", "name": "Ania" });

    assert_eq!(StatusCode::UNAUTHORIZED, party.sent("/api/singers", ania.clone()).await);
    assert_eq!(StatusCode::UNAUTHORIZED, party.status_of("/api/state").await);
    assert_eq!(StatusCode::OK, party.sent("/api/singers?pin=1234", ania).await);
}

#[tokio::test]
async fn another_phone_takes_a_name_only_after_it_was_asked() {
    let party = Party::started().await;
    change(&party, json!({ "action": "join", "client": CLIENT, "name": "Ania" })).await;
    change(&party, json!({ "action": "difficulty", "name": "Ania", "difficulty": "Hard" })).await;
    let claim =
        |name: &str, from_phone: bool| json!({ "action": "claim", "client": OTHER, "name": name, "fromPhone": from_phone });

    let asked = change(&party, claim("ania", false)).await;
    assert_eq!((StatusCode::CONFLICT, json!({ "message": "has_phone" })), asked);
    assert_eq!("Ania", state(&party, CLIENT).await["me"]);

    assert_eq!((StatusCode::OK, json!({ "name": "Ania" })), change(&party, claim("ania", true)).await);
    let (before, now) = (state(&party, CLIENT).await, state(&party, OTHER).await);
    assert_eq!((&Value::Null, &json!("Ania")), (&before["me"], &now["me"]));
    assert_eq!(json!([{ "name": "Ania", "hasPhone": true, "difficulty": "Hard" }]), now["singers"]);

    assert_eq!((StatusCode::CONFLICT, json!({ "message": "unknown" })), change(&party, claim("Ola", true)).await);
    change(&party, json!({ "action": "add", "name": "Tomek" })).await;
    assert_eq!(StatusCode::OK, change(&party, claim("Tomek", false)).await.0, "nobody's phone: nobody is asked");
    assert_eq!("Tomek", state(&party, OTHER).await["me"]);
    assert_eq!(StatusCode::BAD_REQUEST, change(&party, json!({ "action": "claim", "name": "Tomek" })).await.0);
}
