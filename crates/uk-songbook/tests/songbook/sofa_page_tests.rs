//! Not from C#: the one page of the sofa (step S3) against the server, read out of the page itself, so neither can
//! change without the other. What it does in a browser: `tools/sofa_check.py`.

use std::collections::BTreeSet;

use regex::Regex;
use serde_json::{Value, json};
use uk_core::players::NameRefused;
use uk_http::reqwest::StatusCode;
use uk_songbook::{SingerRefused, pages};

use crate::party::{CLIENT, Party};

fn all(pattern: &str, page: &str) -> BTreeSet<String> {
    let found: BTreeSet<String> = Regex::new(pattern).unwrap().captures_iter(page).map(|c| c[1].to_owned()).collect();
    assert!(!found.is_empty(), "{pattern} finds nothing");
    found
}

fn missing(fields: BTreeSet<String>, answer: &Value) -> Vec<String> {
    let answer = answer.as_object().unwrap();
    fields.into_iter().filter(|field| !answer.contains_key(field)).collect()
}

/// Ania joined from this phone, Tomek has none.
async fn evening() -> Party {
    let party = Party::started().await;
    let joined = json!({ "action": "join", "client": CLIENT, "name": "Ania" });
    assert_eq!(StatusCode::OK, party.sent("/api/singers?pin=1234", joined).await);
    assert_eq!(StatusCode::OK, party.sent("/api/singers?pin=1234", json!({ "action": "add", "name": "Tomek" })).await);
    party
}

#[tokio::test]
async fn the_page_is_served_and_every_address_it_asks_for_is_there() {
    let party = evening().await;
    assert_eq!(StatusCode::OK, party.status_of("/sofa").await);

    let mut asked = all(r#"(?:call|fetch)\('(/[a-z/-]*)"#, pages::SOFA);
    asked.extend(all(r#"src="(/[a-z./-]*)""#, pages::SOFA));

    let expected =
        ["/api/library", "/api/queue", "/api/singers", "/api/state", "/api/texts", "/api/verify-pin", "/songbook-search.js"];
    assert_eq!(BTreeSet::from(expected.map(str::to_owned)), asked);
    for path in asked {
        let status = if ["/api/singers", "/api/queue"].contains(&path.as_str()) {
            party.sent(&format!("{path}?pin=1234"), json!({})).await
        } else {
            party.status_of(&format!("{path}?pin=1234")).await
        };
        assert!(status.is_success() || status == StatusCode::BAD_REQUEST, "{path} {status}");
    }
}

#[tokio::test]
async fn the_page_gets_every_field_it_reads() {
    let party = evening().await;
    let state = party.json(&format!("/api/state?pin=1234&client={CLIENT}")).await;

    assert_eq!(Vec::<String>::new(), missing(all(r"\bstate\.(\w+)", pages::SOFA), &state));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bsinger\.(\w+)", pages::SOFA), &state["singers"][1]));
    assert_eq!(json!("Ania"), state["me"]);

    let catalog = party.unpacked("/api/library?v=1").await;
    let row = catalog["songs"][0].as_array().unwrap().len();
    for column in all(r"\bsong\[(\d+)\]", pages::SOFA) {
        assert!(column.parse::<usize>().unwrap() < row, "column {column}");
    }
    let duet = catalog["songs"].as_array().unwrap().iter().find(|song| song[0] == "duet").unwrap();
    assert_eq!(json!(1), duet[9], "the page reads a duet from column 9");
}

#[tokio::test]
async fn every_action_the_page_sends_is_understood() {
    let party = evening().await;
    let actions = all(r"action:'(\w+)'", pages::SOFA);
    assert_eq!(BTreeSet::from(["add", "join", "remove", "rename"].map(str::to_owned)), actions);

    // In this order: Zosia comes, Ania becomes Anna, Tomek becomes Tomasz and goes.
    for (action, name) in [("add", "Zosia"), ("join", "Anna"), ("rename", "Tomek"), ("remove", "Tomasz")] {
        let body = json!({ "action": action, "client": CLIENT, "name": name, "new": "Tomasz" });
        assert_eq!(StatusCode::OK, party.sent("/api/singers?pin=1234", body).await, "{action}");
    }
}

#[tokio::test]
async fn every_text_of_the_page_is_there_in_both_languages() {
    let party = Party::started().await;
    let mut keys = all(r#"data-t[pa]?="([^"]+)""#, pages::SOFA);
    keys.extend(all(r"\bt\('([\w.]+)'", pages::SOFA));
    // Put together from a code.
    keys.remove("sofa.refused_");
    keys.remove("sofa.queue_");
    keys.extend(["gone", "unknown_singer", "unknown_mic", "singers", "later"].map(|code| format!("sofa.queue_{code}")));
    keys.extend(["sofa.added", "sofa.added_next"].map(str::to_owned));
    let codes = [NameRefused::Empty, NameRefused::Taken, NameRefused::MicName].map(SingerRefused::Name);
    let codes = codes.into_iter().chain([SingerRefused::Unknown, SingerRefused::Later]);
    keys.extend(codes.map(|code| format!("sofa.refused_{code}")));

    for lang in ["en", "pl"] {
        let answer = party.json(&format!("/api/texts?lang={lang}")).await;
        assert_eq!(lang, answer["lang"]);
        let texts = answer["texts"].as_object().unwrap();
        let missing: Vec<&String> = keys.iter().filter(|key| !texts.contains_key(*key)).collect();
        assert!(missing.is_empty(), "{lang}: {missing:?}");
    }
}

#[test]
fn the_page_knows_no_way_over_the_internet_and_plays_nothing() {
    let page = pages::SOFA.to_lowercase();
    for word in ["https://", "http://", "<audio", "<video", "<iframe", "audiocontext", "getusermedia", "mediarecorder"] {
        assert!(!page.contains(word), "{word}");
    }
}
