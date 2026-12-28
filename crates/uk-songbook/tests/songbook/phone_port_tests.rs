//! The phones' own port: HTTPS with a certificate of our own, a secret per phone, and the PIN of the party.

use serde_json::{Value, json};
use uk_http::reqwest::{self, StatusCode};

use crate::party::Party;

const CLIENT: &str = "telephoneabc";

fn question() -> Vec<u8> {
    let mut bytes = vec![3, 0, 0, 0, 0, 0, 0, 0];
    bytes.extend(12.5f64.to_le_bytes());
    bytes
}

/// A browser behind the warning.
fn past_the_warning() -> reqwest::Client {
    uk_http::client().no_proxy().no_gzip().danger_accept_invalid_certs(true).build().unwrap()
}

async fn wish(party: &Party, body: Value) -> Value {
    let answer = party.post("/api/phone-mic", &body).send().await.unwrap();
    assert_eq!(answer.status(), StatusCode::OK, "{body}");
    answer.json().await.unwrap()
}

/// `use` on the songbook's port, `enter` on the phones' port: its address, and the phone's key.
async fn enter(party: &Party, phone: &reqwest::Client) -> (String, String) {
    let used = wish(party, json!({ "action": "use", "client": CLIENT, "lang": "pl" })).await;
    let url = used["url"].as_str().unwrap();
    let (base, token) = url.split_once("/#mic=").unwrap();
    assert_eq!(used["address"], "127.0.0.1");
    assert_eq!(used["ready"], format!("{base}/ready"));
    let token = json!({ "action": "enter", "token": token });
    let entered = phone.post(format!("{base}/api/phone-mic")).json(&token).send().await.unwrap();
    assert_eq!(entered.status(), StatusCode::OK);
    let entered: Value = entered.json().await.unwrap();
    assert_eq!((&entered["client"], &entered["lang"]), (&json!(CLIENT), &json!("pl")));
    // Once only
    let again = phone.post(format!("{base}/api/phone-mic")).json(&token).send().await.unwrap();
    assert_eq!(again.status(), StatusCode::GONE);
    (base.to_owned(), entered["key"].as_str().unwrap().to_owned())
}

#[tokio::test]
async fn a_phone_gets_in_over_https_and_sends_with_its_key_only() {
    let party = Party::new().start().await;
    let phone = past_the_warning();
    let (base, key) = enter(&party, &phone).await;

    let ready = phone.get(format!("{base}/ready")).send().await.unwrap();
    assert_eq!(ready.status(), StatusCode::NO_CONTENT);
    assert_eq!(ready.headers()["access-control-allow-origin"], "*");
    // The same page and routes, over TLS
    assert_eq!(phone.get(format!("{base}/api/state")).send().await.unwrap().status(), StatusCode::OK);
    // The songbook's own port has nothing of the sound, and the token is not taken there
    assert_eq!(party.status_of("/ready").await, StatusCode::NOT_FOUND);
    let enter_there = party.post("/api/phone-mic", &json!({ "action": "enter", "token": "x" })).send().await.unwrap();
    assert_eq!(enter_there.status(), StatusCode::NOT_FOUND);

    let send = |key: &str| phone.post(format!("{base}/mic/post?client={CLIENT}&key={key}&rate=48000")).body(question());
    assert_eq!(send("00000000").send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(send(&key).send().await.unwrap().status(), StatusCode::OK);
    party.app.phones.0.lock().unwrap().flags = 1;
    let answer = send(&key).send().await.unwrap().bytes().await.unwrap();
    assert_eq!(answer.len(), 24 + 8);
    assert_eq!(answer[24..], [4, 1, 0, 0, 0, 0, 0, 0]);

    let state = party.json(&format!("/api/state?client={CLIENT}")).await;
    assert_eq!(state["phoneMics"], true);
    let mine: Vec<_> = state["mics"].as_array().unwrap().iter().filter(|mic| mic["mine"] == true).collect();
    assert_eq!((mine.len(), &mine[0]["phone"], &mine[0]["mic"]), (1, &json!(true), &json!(5)));
    assert!(party.json("/api/state?client=anotherphone").await["mics"].as_array().unwrap().iter().all(|mic| mic["mine"] != true));

    let stop = json!({ "action": "stop", "client": CLIENT });
    assert_eq!(party.post("/api/phone-mic", &stop).send().await.unwrap().status(), StatusCode::OK);
    assert_eq!(send(&key).send().await.unwrap().status(), StatusCode::GONE);
    assert_eq!(party.app.phones.0.lock().unwrap().stopped, [CLIENT]);
}

#[tokio::test]
async fn the_partys_pin_holds_on_the_phone_port_and_a_full_house_takes_no_more() {
    let party = Party::with(|document| (document.pin_enabled, document.pin) = (true, "4321".into())).start().await;
    let phone = past_the_warning();
    let use_it = json!({ "action": "use", "client": CLIENT, "lang": "en" });
    let refused = party.post("/api/phone-mic", &use_it).send().await.unwrap();
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    let used: Value = party.post("/api/phone-mic?pin=4321", &use_it).send().await.unwrap().json().await.unwrap();
    let (base, token) = used["url"].as_str().unwrap().split_once("/#mic=").unwrap();
    let entered = phone.post(format!("{base}/api/phone-mic")).json(&json!({ "action": "enter", "token": token }));
    let entered: Value = entered.send().await.unwrap().json().await.unwrap();
    assert_eq!(entered["pin"], "4321");
    let key = entered["key"].as_str().unwrap();
    let send = |pin: &str| phone.post(format!("{base}/mic/post?client={CLIENT}&key={key}&rate=48000{pin}")).body(question());
    assert_eq!(send("").send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(send("&pin=4321").send().await.unwrap().status(), StatusCode::OK);

    party.app.phones.0.lock().unwrap().full = true;
    let full = party.post("/api/phone-mic?pin=4321", &use_it).send().await.unwrap();
    assert_eq!(full.status(), StatusCode::CONFLICT);
    assert_eq!(full.json::<Value>().await.unwrap()["message"], "phone_mic.full");
}

#[tokio::test]
async fn the_key_of_a_phone_stays_from_one_evening_to_the_next() {
    let party = Party::new().start().await;
    let phone = past_the_warning();
    let (_, first) = enter(&party, &phone).await;
    party.songbook.stop().await;
    party.songbook.start().await;
    let (_, again) = enter(&party, &phone).await;
    assert_eq!(first, again);
}

async fn said(party: &Party, body: &Value) {
    let answer = party.post("/api/phone-mic", body).send().await.unwrap();
    assert_eq!(answer.status(), StatusCode::OK, "{body}");
}

#[tokio::test]
async fn the_tv_hears_of_a_phone_in_the_warning_until_it_is_past_it() {
    let party = Party::new().start().await;
    let in_it = json!({ "action": "warning", "client": CLIENT, "browser": "iphone" });
    said(&party, &in_it).await;
    said(&party, &json!({ "action": "back", "client": CLIENT })).await;
    said(&party, &in_it).await;
    enter(&party, &past_the_warning()).await;
    said(&party, &in_it).await;
    said(&party, &json!({ "action": "stop", "client": CLIENT })).await;
    let iphone = Some("iphone 127.0.0.1".to_owned());
    assert_eq!(party.app.phones.0.lock().unwrap().warnings, [iphone.clone(), None, iphone.clone(), None, iphone, None]);
}
