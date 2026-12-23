//! Not from C#: what a phone shows of one song (its words, its chorus, how often it was sung and how it was rated), and the
//! end of the evening.

use serde_json::{Value, json};
use uk_core::songs::ultrastar_parser::parse_notes;
use uk_http::reqwest::StatusCode;
use uk_songbook::{GameCommand, SongWords, WordsLine};

use crate::party::{CLIENT, Party};

fn words(chart: &str) -> Vec<(String, Option<i32>)> {
    match SongWords::of(&parse_notes(chart)) {
        SongWords::Lines(lines) => lines.into_iter().map(|WordsLine { text, voice }| (text, voice)).collect(),
        other => panic!("{other:?}"),
    }
}

fn line(text: &str, voice: Option<i32>) -> (String, Option<i32>) {
    (text.to_owned(), voice)
}

#[test]
fn words_are_joined_from_their_syllables() {
    let chart = "#BPM:100\n: 0 4 60 Wa\n: 4 4 60 ter\n: 8 4 60 loo \n* 12 4 60 ~\n: 16 4 60  I\n- 20\n: 24 4 60 was\n- 30\n: 32 2 60 ~\nE\n";
    assert_eq!([line("Waterloo I", Some(0)), line("was", Some(0))], words(chart)[..], "a line of held vowels alone is none");
}

#[test]
fn a_duets_lines_come_in_the_order_they_are_sung_with_whose_they_are() {
    let chart = "#BPM:100\nP1\n: 0 4 60 First\n- 6\n: 40 4 60 Both\nP2\n: 20 4 60 Second\n- 30\n: 40 4 62 Both\nE\n";
    assert_eq!([line("First", Some(0)), line("Second", Some(1)), line("Both", None)], words(chart)[..]);
}

#[test]
fn a_chart_without_notes_has_no_words() {
    assert_eq!(SongWords::None, SongWords::of(&parse_notes("#BPM:100\nE\n")));
}

#[tokio::test]
async fn a_phone_gets_words_and_chorus_or_hears_there_are_none() {
    let party = Party::started().await;
    let duet = party.json("/api/words?id=duet").await;
    assert_eq!(json!([["I ask you this", 0], ["And I ask you that", 1], ["Do not ask us", null]]), duet["lines"]);
    assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/words?id=toto").await);
    assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/words?id=unknown").await);
    assert_eq!(StatusCode::BAD_REQUEST, party.status_of("/api/words").await);
    assert_eq!(json!({ "sec": 20.0 }), party.json("/api/chorus?id=abba").await);
    assert_eq!(StatusCode::BAD_REQUEST, party.status_of("/api/chorus?id=").await);
}

#[tokio::test]
async fn the_numbers_have_a_version_of_their_own() {
    let party = Party::started().await;
    let state = party.json("/api/state").await;
    assert_eq!(json!({}), party.unpacked("/api/numbers").await["songs"]);

    let rated = json!({ "songId": "abba", "client": CLIENT, "liked": 5 });
    assert_eq!(StatusCode::OK, party.sent("/api/rate", rated).await);

    let after = party.json("/api/state").await;
    assert_ne!(state["numbersVersion"], after["numbersVersion"]);
    assert_eq!(state["libraryVersion"], after["libraryVersion"], "the songs are not sent again");
    let numbers = party.unpacked("/api/numbers").await;
    assert_eq!((&after["numbersVersion"], &json!({ "abba": [0, 1, 5.0, null, 0] })), (&numbers["v"], &numbers["songs"]));
}

#[tokio::test]
async fn the_end_of_the_evening_gives_its_summary_once() {
    let party = Party::started().await;
    let end = async || {
        let answer = party.post("/api/evening", &json!({ "action": "end" })).send().await.unwrap();
        (answer.status(), answer.json::<Value>().await.unwrap())
    };
    assert_eq!(StatusCode::BAD_REQUEST, party.sent("/api/evening", json!({ "action": "start" })).await);

    party.app.party.lock().unwrap().mics.singing = vec![1];
    assert_eq!((StatusCode::CONFLICT, json!({ "code": "in_song" })), end().await);
    party.app.party.lock().unwrap().mics.singing.clear();

    let (status, summary) = end().await;
    assert_eq!(StatusCode::OK, status);
    assert_eq!((&json!("Waterloo"), &json!("Anna")), (&summary["bestTitle"], &summary["singers"][0]["name"]));
    assert_eq!((StatusCode::OK, Value::Null), end().await, "nothing was sung since");
}

#[tokio::test]
async fn one_phone_queues_as_many_songs_as_it_likes_also_the_same_one() {
    let party = Party::started().await;
    let join = json!({ "action": "join", "client": CLIENT, "name": "Ania" });
    assert_eq!(StatusCode::OK, party.sent("/api/singers", join).await);
    for i in 0..60 {
        let song = ["queen", "queen", "abba"][i % 3];
        let add = json!({ "action": "add", "songId": song, "singers": [{ "name": "Ania" }], "client": CLIENT });
        assert_eq!(StatusCode::OK, party.sent("/api/queue", add).await, "{i}");
    }
    assert_eq!(60, party.json("/api/controls").await["queue"].as_array().unwrap().len());
}

#[tokio::test]
async fn a_phone_closes_the_result() {
    let party = Party::started().await;
    party.app.party.lock().unwrap().result_open = true;
    assert_eq!(json!(true), party.json("/api/state").await["resultOpen"]);
    assert_eq!(StatusCode::OK, party.sent("/api/control", json!({ "action": "close-result" })).await);
    assert_eq!([GameCommand::CloseResult], party.app.commands()[..]);
    assert_eq!(json!(false), party.json("/api/state").await["resultOpen"]);
}
