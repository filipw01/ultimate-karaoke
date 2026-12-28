//! A phone adds a song with its singers, directly (step S3, "who sings").

use serde_json::{Value, json};
use uk_core::players::{MicNow, NextSinger, Who};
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

/// Everybody of `singers` has come, in this order; the phone is the first one's.
async fn evening_of(singers: &[&str]) -> Party {
    let party = Party::started().await;
    let mut evening = uk_core::players::EveningSingers::default();
    for (at, name) in singers.iter().enumerate() {
        evening.add(name, (at == 0).then_some(CLIENT), &crate::fake_app::mics()).unwrap();
    }
    party.app.party.lock().unwrap().singers = evening;
    party
}

async fn chosen(party: &Party, of: &str) -> Vec<(String, Option<u64>)> {
    let state = party.json(&format!("/api/state?client={CLIENT}")).await;
    let row = |one: &Value| (one["name"].as_str().map_or_else(|| one["mic"].to_string(), str::to_owned), one["voice"].as_u64());
    state[of].as_array().unwrap().iter().map(row).collect()
}

fn solo(names: &[&str]) -> Vec<(String, Option<u64>)> {
    names.iter().map(|name| ((*name).to_owned(), None)).collect()
}

#[tokio::test]
async fn everybody_sings_unless_somebody_says_otherwise() {
    assert_eq!(solo(&["Ania"]), chosen(&evening_of(&["Ania"]).await, "soloDefaults").await);

    let four = evening_of(&["Ania", "Tomek", "Ola", "Ben"]).await;
    // Not the last line-up, and no voice without a name while anybody has one
    four.app.party.lock().unwrap().singers.remember_sung(&[name("Tomek", None)]);
    four.app.party.lock().unwrap().mics.now[2].holder = Some(Who::Voice(3));
    assert_eq!(solo(&["Ania", "Tomek", "Ola", "Ben"]), chosen(&four, "soloDefaults").await);
    let duet = [("Ania", 0), ("Tomek", 1), ("Ola", 0), ("Ben", 1)].map(|(name, voice)| (name.to_owned(), Some(voice)));
    assert_eq!(duet.to_vec(), chosen(&four, "duetDefaults").await);

    assert_eq!(solo(&["1", "2", "3"]), chosen(&evening_of(&[]).await, "soloDefaults").await, "all usable microphones");
}

#[tokio::test]
async fn of_more_than_four_the_one_ordering_comes_first_then_who_holds_a_microphone() {
    let party = evening_of(&["Ania", "Tomek", "Ola", "Ben", "Ewa", "Jan"]).await;
    let body = json!({ "action": "join", "client": "fedcba9876543210", "name": "Zosia" });
    assert_eq!(StatusCode::OK, party.sent("/api/singers", body).await);
    party.app.party.lock().unwrap().mics.now[1].holder = Some(Who::Name("Jan".into()));
    // Not usable: as good as none
    party.app.party.lock().unwrap().mics.now[3].holder = Some(Who::Name("Ewa".into()));

    assert_eq!(solo(&["Ania", "Jan", "Tomek", "Ola"]), chosen(&party, "soloDefaults").await);
    let last = party.json("/api/state?client=fedcba9876543210").await;
    let names: Vec<_> = last["soloDefaults"].as_array().unwrap().iter().map(|one| one["name"].as_str().unwrap()).collect();
    assert_eq!(["Zosia", "Jan", "Ania", "Tomek"], names[..]);
}

/// As many as there are microphones, never fewer than four: nobody with four of them gets a song for five.
#[tokio::test]
async fn with_eight_microphones_eight_sing() {
    assert_eq!([4, 4, 5, 8, 8], [0, 4, 5, 8, 9].map(uk_songbook::most_singers));
    let party = evening_of(&["Ania", "Tomek", "Ola", "Ben", "Ewa", "Jan", "Zosia", "Iga", "Max"]).await;
    let slot = |mic| MicNow { mic, usable: true, holder: None, idle_since: 0, phone: false };
    party.app.party.lock().unwrap().mics.now = (1..=8).map(slot).collect();

    assert_eq!(solo(&["Ania", "Tomek", "Ola", "Ben", "Ewa", "Jan", "Zosia", "Iga"]), chosen(&party, "soloDefaults").await);
    let duet: Vec<_> = chosen(&party, "duetDefaults").await.into_iter().map(|(_, voice)| voice.unwrap()).collect();
    assert_eq!(vec![0, 1, 0, 1, 0, 1, 0, 1], duet);
}

async fn rename(party: &Party, entry: &str, singers: Value) -> (StatusCode, Value) {
    let body = json!({ "action": "singers", "songId": entry, "singers": singers, "client": CLIENT });
    let answer = party.post("/api/queue", &body).send().await.unwrap();
    let status = answer.status();
    (status, answer.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn a_queued_song_gets_other_singers_and_keeps_its_place() {
    let party = evening().await;
    assert_eq!(StatusCode::OK, add(&party, "queen", json!([{ "name": "Ania" }]), false).await.0);
    assert_eq!(StatusCode::OK, add(&party, "duet", json!([{ "name": "Ania", "voice": 0 }]), false).await.0);

    assert_eq!(StatusCode::OK, rename(&party, "queen", json!([{ "name": "tomek" }, { "mic": 2 }])).await.0);
    let both = json!([{ "name": "Tomek", "voice": 0 }, { "name": "Ania", "voice": 1 }]);
    assert_eq!(StatusCode::OK, rename(&party, "duet", both.clone()).await.0);

    let controls = party.json("/api/controls").await;
    assert_eq!((&json!("queen"), &json!("duet")), (&controls["queue"][0]["id"], &controls["queue"][1]["id"]));
    assert_eq!(json!([{ "name": "Tomek" }, { "mic": 2 }]), controls["singers"]["queen"]);
    assert_eq!(both, controls["singers"]["duet"]);

    for (singers, code) in [
        (json!([]), "singers"),
        (json!([{ "name": "Zosia" }]), "unknown_singer|Zosia"),
        (json!([{ "name": "Ania", "voice": 0 }]), "singers"),
    ] {
        assert_eq!((StatusCode::CONFLICT, json!({ "message": code })), rename(&party, "queen", singers).await);
    }
    assert_eq!(StatusCode::NOT_FOUND, rename(&party, "abba", json!([{ "name": "Ania" }])).await.0, "gone");
}

#[tokio::test]
async fn a_song_that_is_made_has_everybody_until_somebody_changes_it() {
    let party = evening().await;
    let make = async |body: Value| {
        let answer = party.post("/api/make", &body).send().await.unwrap();
        (answer.status(), answer.json::<Value>().await.unwrap())
    };
    let start = json!({ "action": "start", "client": CLIENT, "source": "fixture", "words": null });
    assert_eq!(json!([{ "name": "Ania" }, { "name": "Tomek" }]), make(start).await.1["singers"]);
    let gone = json!({ "action": "singers", "id": "one", "singers": [{ "name": "Zosia" }] });
    let refused = json!({ "code": "singers", "message": "unknown_singer|Zosia" });
    assert_eq!((StatusCode::CONFLICT, refused), make(gone).await);
    let change = json!({ "action": "singers", "id": "one", "singers": [{ "name": "Tomek" }] });
    assert_eq!(json!([{ "name": "Tomek" }]), make(change).await.1["singers"]);
    assert_eq!("queued", make(json!({ "action": "status", "id": "one" })).await.1["step"]);
    assert_eq!(json!([{ "name": "Tomek" }]), party.json("/api/controls").await["singers"]["made"]);
    let bad = json!({ "action": "singers", "id": "one", "singers": [{}] });
    assert_eq!(StatusCode::BAD_REQUEST, party.sent("/api/make", bad).await);
}
