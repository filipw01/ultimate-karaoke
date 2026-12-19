//! Not from C#: Tonight on the phones (step S3): who sang how much, every song with its points.

use serde_json::{Value, json};
use uk_http::reqwest::StatusCode;
use uk_songbook::{PhoneSession, PhoneSessionSong, PhoneSessionSummary, PhoneSingerScore, TonightScores};

use crate::party::Party;

fn sung(title: &str, singers: &[(i32, Option<&str>, i32)]) -> PhoneSessionSong {
    let singers = singers.iter().map(|&(player_id, name, score)| PhoneSingerScore {
        voice: 0,
        player_id,
        name: name.map(str::to_owned),
        share: Some(f64::from(score) / 10_000.0),
        score,
    });
    PhoneSessionSong {
        song_id: title.to_owned(),
        title: title.to_owned(),
        artist: "Artist".to_owned(),
        started_at: "2026-12-19T20:00:00Z".to_owned(),
        finished: true,
        counted: true,
        sung_sec: 180.0,
        speed: 1.0,
        singers: singers.collect(),
    }
}

/// Ania twice (once spelled "ania"), Tomek once, and the unnamed voice of microphone 2.
fn evening() -> PhoneSessionSummary {
    let session = PhoneSession { id: 7, name: None, started_at: "2026-12-19T19:55:00Z".to_owned(), ended_at: None, songs: 3 };
    PhoneSessionSummary {
        session,
        songs: vec![
            sung("Waterloo", &[(1, Some("Ania"), 5000)]),
            sung("Africa", &[(1, Some("Tomek"), 7000), (2, None, 2000)]),
            sung("Roxanne", &[(3, Some("ania"), 3000)]),
        ],
        best: None,
        best_title: None,
        best_artist: None,
        singers: Vec::new(),
    }
}

#[tokio::test]
async fn every_phone_sees_who_sang_how_much_and_the_latest_song_first() {
    let party = Party::started().await;
    party.app.party.lock().unwrap().tonight = Some(evening());

    let tonight = party.json("/api/tonight").await;

    let singers = json!([
        { "name": "Ania", "mic": null, "score": 8000, "songs": 2 },
        { "name": "Tomek", "mic": null, "score": 7000, "songs": 1 },
        { "name": null, "mic": 2, "score": 2000, "songs": 1 },
    ]);
    assert_eq!(singers, tonight["singers"]);
    let titles: Vec<&Value> = tonight["songs"].as_array().unwrap().iter().map(|song| &song["title"]).collect();
    assert_eq!(vec!["Roxanne", "Africa", "Waterloo"], titles);
    assert_eq!(
        json!({ "playerId": 2, "voice": 0, "name": null, "share": 0.2, "score": 2000 }),
        tonight["songs"][1]["singers"][1]
    );
    assert_eq!(7, tonight["session"]["id"]);
}

#[test]
fn before_the_first_song_there_is_nothing() {
    assert_eq!(TonightScores::default(), TonightScores::of(None));
    assert_eq!(json!({ "session": null, "singers": [], "songs": [] }), serde_json::to_value(TonightScores::of(None)).unwrap());
}

#[tokio::test]
async fn tonight_needs_the_party_pin_when_it_is_on() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;

    assert_eq!(StatusCode::UNAUTHORIZED, party.status_of("/api/tonight").await);
    assert_eq!(StatusCode::OK, party.status_of("/api/tonight?pin=1234").await);
}
