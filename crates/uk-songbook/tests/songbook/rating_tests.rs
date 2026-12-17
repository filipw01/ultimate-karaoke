//! The songbook checks what a phone sends before the app sees it.

use serde_json::{Value, json};
use uk_http::reqwest::StatusCode;

use crate::party::{CLIENT, Party};

async fn rate(party: &Party, rating: Value) -> StatusCode {
    party.sent("/api/rate", rating).await
}

#[tokio::test]
async fn rate_one_question_reaches_the_app() {
    let party = Party::started().await;
    assert_eq!(StatusCode::OK, rate(&party, json!({ "songId": "abba", "client": CLIENT, "liked": 5 })).await);
    assert_eq!([("abba".to_owned(), CLIENT.to_owned(), Some(5), None)], party.app.rated.lock().unwrap()[..]);
}

#[tokio::test]
async fn rate_stars_outside_one_to_five_are_refused() {
    let party = Party::started().await;
    for (liked, accuracy) in [(Some(0), None), (Some(6), Some(3)), (Some(3), Some(-2)), (None, None)] {
        let rating = json!({ "songId": "abba", "client": CLIENT, "liked": liked, "accuracy": accuracy });
        assert_eq!(StatusCode::BAD_REQUEST, rate(&party, rating).await, "{liked:?} {accuracy:?}");
    }
    assert!(party.app.rated.lock().unwrap().is_empty());
}

#[tokio::test]
async fn rate_without_song_or_phone_is_refused() {
    let party = Party::started().await;
    for (song_id, client) in [("abba", "short"), ("abba", "a1b2c3d4-e5f6"), ("", CLIENT)] {
        let rating = json!({ "songId": song_id, "client": client, "liked": 4 });
        assert_eq!(StatusCode::BAD_REQUEST, rate(&party, rating).await, "{song_id} {client}");
    }
    assert!(party.app.rated.lock().unwrap().is_empty());
}

#[tokio::test]
async fn rate_song_not_open_for_rating_is_closed() {
    let party = Party::started().await;
    let response = party.post("/api/rate", &json!({ "songId": "toto", "client": CLIENT, "accuracy": 2 })).send().await.unwrap();
    assert_eq!(StatusCode::CONFLICT, response.status());
    assert_eq!(json!({ "message": "closed" }), response.json::<Value>().await.unwrap());
}

#[tokio::test]
async fn rate_party_pin_is_needed_like_for_requests() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    let rating = json!({ "songId": "abba", "client": CLIENT, "liked": 3 });
    assert_eq!(StatusCode::UNAUTHORIZED, party.sent("/api/rate", rating.clone()).await);
    assert_eq!(StatusCode::UNAUTHORIZED, party.sent("/api/rate?pin=9999", rating.clone()).await);
    assert_eq!(StatusCode::OK, party.sent("/api/rate?pin=1234", rating).await);
    assert_eq!(1, party.app.rated.lock().unwrap().len());
}

#[tokio::test]
async fn rating_gives_count_and_liked() {
    let party = Party::started().await;
    assert_eq!(r#"{"count":3,"liked":4.25}"#, party.get("/api/rating?id=abba").await.text().await.unwrap());
    assert_eq!(json!({ "count": 0, "liked": null }), party.json("/api/rating?id=toto").await);
    assert_eq!(StatusCode::BAD_REQUEST, party.status_of("/api/rating").await);
}
