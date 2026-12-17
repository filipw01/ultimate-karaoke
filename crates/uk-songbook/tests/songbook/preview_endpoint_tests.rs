use uk_http::reqwest::{StatusCode, header};
use uk_songbook::Preview;

use crate::party::Party;

fn clip() -> Vec<u8> {
    (0..1000).map(|i| i as u8).collect()
}

async fn party() -> Party {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    let file = party.folder.path().join("clip.mp3");
    std::fs::write(&file, clip()).unwrap();
    let previews = [("usdb::42".to_owned(), Preview::Ready(file)), ("later".to_owned(), Preview::Later)];
    party.app.previews.lock().unwrap().extend(previews);
    party
}

#[tokio::test]
async fn preview_the_clip_for_the_party_pin() {
    let party = party().await;

    assert_eq!(StatusCode::UNAUTHORIZED, party.status_of("/api/preview?id=usdb::42").await);
    assert_eq!(StatusCode::UNAUTHORIZED, party.status_of("/api/preview?id=usdb::42&pin=9999").await);

    let response = party.get("/api/preview?id=usdb::42&pin=1234").await;
    assert_eq!(StatusCode::OK, response.status());
    assert_eq!("audio/mpeg", response.headers()[header::CONTENT_TYPE]);
    assert_eq!("private, max-age=3600", response.headers()[header::CACHE_CONTROL]);
    assert_eq!(clip(), response.bytes().await.unwrap());
}

#[tokio::test]
async fn preview_in_pieces_as_safari_asks_for_it() {
    let party = party().await;

    let part = party.http.get(party.url("/api/preview?id=usdb::42&pin=1234")).header(header::RANGE, "bytes=0-1");
    let part = part.send().await.unwrap();

    assert_eq!(StatusCode::PARTIAL_CONTENT, part.status());
    assert_eq!("bytes 0-1/1000", part.headers()[header::CONTENT_RANGE]);
    assert_eq!(2, part.bytes().await.unwrap().len());
}

#[tokio::test]
async fn preview_none_is_not_found_not_now_is_unavailable() {
    let party = party().await;
    assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/preview?id=none&pin=1234").await);
    assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/preview?pin=1234").await);
    assert_eq!(StatusCode::SERVICE_UNAVAILABLE, party.status_of("/api/preview?id=later&pin=1234").await);
}

#[tokio::test]
async fn youtube_link_is_gone() {
    assert_eq!(StatusCode::NOT_FOUND, party().await.status_of("/api/youtube?id=usdb::42&pin=1234").await);
}
