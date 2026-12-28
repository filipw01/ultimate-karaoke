use std::sync::atomic::Ordering;

use serde_json::{Value, json};
use uk_http::reqwest::{StatusCode, header};
use uk_songbook::{BackgroundAction, GameCommand};

use crate::fake_app::song;
use crate::party::{CLIENT, Party, http_client};

fn asking(song_id: &str, guest: &str) -> Value {
    json!({ "songId": song_id, "guest": guest, "client": CLIENT })
}

#[tokio::test]
async fn an_open_party_needs_no_pin() {
    let party = Party::started().await;
    for path in ["/", "/sofa", "/api/texts", "/api/verify-pin", "/api/state", "/api/library"] {
        assert_eq!(StatusCode::OK, party.status_of(path).await, "{path}");
    }
    assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/songs").await);
}

/// The owner's choice (D19): anybody on the network may be the host.
#[tokio::test]
async fn without_a_pin_anybody_can_control_playback() {
    for blank in [false, true] {
        let party = Party::with(|document| {
            if blank {
                (document.pin_enabled, document.pin) = (true, " ".to_owned());
            }
        });
        let party = party.start().await;
        for path in ["/", "/sofa", "/api/verify-pin", "/api/controls", "/api/tonight"] {
            for query in ["", "?pin=", "?pin=9999"] {
                assert_eq!(StatusCode::OK, party.status_of(&format!("{path}{query}")).await, "{path}{query}");
            }
        }
        assert_eq!(StatusCode::OK, party.sent("/api/control", json!({ "action": "pause" })).await);
        assert_eq!(1, party.app.commands().len());
    }
}

#[tokio::test]
async fn a_pin_that_is_switched_counts_at_once_on_the_phone() {
    let party = Party::started().await;
    for (enabled, without) in [(true, StatusCode::UNAUTHORIZED), (false, StatusCode::OK)] {
        party.songbook.set_pin_enabled(enabled);
        assert_eq!(without, party.status_of("/api/controls").await);
        assert_eq!(StatusCode::OK, party.status_of("/api/controls?pin=1234").await);
    }
}

async fn unpacked_page(response: uk_http::reqwest::Response) -> String {
    assert_eq!("gzip", response.headers()[header::CONTENT_ENCODING]);
    let packed = response.bytes().await.unwrap();
    std::io::read_to_string(flate2::read::GzDecoder::new(&packed[..])).unwrap()
}

/// A browser asks for them on its own, without the PIN.
#[tokio::test]
async fn the_page_names_its_icons_and_both_are_there() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    for (path, kind, starts) in
        [("/favicon.svg", "image/svg+xml", &b"<svg "[..]), ("/apple-touch-icon.png", "image/png", b"\x89PNG")]
    {
        assert!(uk_songbook::pages::SOFA.contains(&format!("href=\"{path}\"")), "{path}");
        let icon = party.get(path).await;
        assert_eq!((StatusCode::OK, kind), (icon.status(), icon.headers()[header::CONTENT_TYPE].to_str().unwrap()));
        let icon = icon.bytes().await.unwrap();
        assert!(icon.starts_with(starts) && icon.len() < 10_000, "{path}: {} bytes", icon.len());
    }
}

#[tokio::test]
async fn the_letters_need_no_pin_and_are_kept_for_good() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    for name in ["figtree", "figtree-ext", "bricolage", "bricolage-ext"] {
        let font = party.get(&format!("/fonts/{name}.woff2")).await;
        assert_eq!((StatusCode::OK, "font/woff2"), (font.status(), font.headers()[header::CONTENT_TYPE].to_str().unwrap()));
        assert_eq!("public, max-age=31536000, immutable", font.headers()[header::CACHE_CONTROL]);
        assert!(font.bytes().await.unwrap().starts_with(b"wOF2"), "{name}");
    }
    assert_eq!(StatusCode::NOT_FOUND, party.status_of("/fonts/OFL.txt").await);
}

/// A script's address cannot carry the PIN.
#[tokio::test]
async fn the_script_for_more_than_four_microphones_is_apart_with_its_words_in_every_language() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    let response = party.get("/sofa-eight.js").await;
    let header = |name| response.headers()[name].to_str().unwrap().to_owned();
    assert_eq!(StatusCode::OK, response.status());
    assert_eq!("text/javascript; charset=utf-8", header(header::CONTENT_TYPE));
    assert_eq!("no-cache", header(header::CACHE_CONTROL));
    let tag = header(header::ETAG);
    let script = unpacked_page(response).await;
    let (texts, rest) = script.strip_prefix("const EIGHT_TEXTS = ").unwrap().split_once(";\n").unwrap();
    let texts: serde_json::Value = serde_json::from_str(texts).unwrap();
    let keys = |language: &str| texts[language].as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys("en"), keys("pl"));
    assert!(keys("en").iter().all(|key| key.starts_with("eight.")));
    assert!(rest.starts_with("const EIGHT_STYLE = `"), "{rest}");

    let again = http_client().get(party.url("/sofa-eight.js")).header(header::IF_NONE_MATCH, tag).send().await.unwrap();
    assert_eq!(StatusCode::NOT_MODIFIED, again.status());
    assert!(!party.get("/api/texts").await.text().await.unwrap().contains("\"eight."), "nobody else pays for them");
    assert!(!unpacked_page(party.get("/").await).await.contains("\"eight."));
}

/// Each further question before the songs are there costs a slow Wi-Fi a round trip.
#[tokio::test]
async fn the_page_brings_the_search_the_words_and_the_version_of_the_catalog() {
    let party = Party::started().await;
    let version = party.json("/api/state").await["libraryVersion"].clone();
    for (path, language) in [("/", "pl"), ("/sofa", "en")] {
        let asked = http_client().get(party.url(path)).header(header::ACCEPT_LANGUAGE, format!("{language};q=0.9"));
        let response = asked.send().await.unwrap();
        assert_eq!("text/html; charset=utf-8", response.headers()[header::CONTENT_TYPE]);
        let page = unpacked_page(response).await;

        let bare = page.replace(' ', "");
        let mut search = uk_songbook::pages::SEARCH.lines().map(str::trim);
        assert!(search.all(|line| line.starts_with("//") || bare.contains(&line.replace(' ', ""))), "{path}");
        assert!(!page.contains("<script src"), "{path}");
        let opened = page.split_once("const OPENED = { library:").unwrap().1.split_once(" };</script>").unwrap().0;
        let (library, texts) = opened.split_once(", texts:").unwrap();
        assert_eq!(version.to_string(), library);
        let texts: Value = serde_json::from_str(texts).unwrap();
        assert_eq!(party.json(&format!("/api/texts?lang={language}")).await, texts);
    }
}

/// Every phone asks for these again and again.
#[tokio::test]
async fn what_phones_ask_again_and_again_is_packed_for_whoever_takes_that() {
    let party = Party::started().await;
    for path in ["/api/state", "/api/controls", "/api/tonight"] {
        let ask = async |takes: &'static str| {
            http_client().get(party.url(path)).header(header::ACCEPT_ENCODING, takes).send().await.unwrap()
        };
        let plain = party.json(path).await;
        for takes in ["gzip, deflate", "br;q=1.0, GZIP;q=0.5"] {
            let answer = ask(takes).await;
            assert_eq!("application/json", answer.headers()[header::CONTENT_TYPE]);
            assert_eq!(plain, serde_json::from_str::<Value>(&unpacked_page(answer).await).unwrap(), "{path}");
        }
        for takes in ["identity", "gzip;q=0, br"] {
            let answer = ask(takes).await;
            assert!(!answer.headers().contains_key(header::CONTENT_ENCODING), "{path} {takes}");
            assert_eq!(plain, answer.json::<Value>().await.unwrap());
        }
    }
}

#[tokio::test]
async fn a_phone_that_has_the_page_is_told_only_that() {
    let party = Party::started().await;
    let ask = async |language: &str, tag: &str| {
        let asked = http_client().get(party.url("/")).header(header::ACCEPT_LANGUAGE, language);
        asked.header(header::IF_NONE_MATCH, tag).send().await.unwrap()
    };
    let first = ask("en", "").await;
    assert_eq!((StatusCode::OK, "no-cache"), (first.status(), first.headers()[header::CACHE_CONTROL].to_str().unwrap()));
    let tag = first.headers()[header::ETAG].to_str().unwrap().to_owned();

    let again = ask("en", &tag).await;
    assert_eq!((StatusCode::NOT_MODIFIED, tag.as_str()), (again.status(), again.headers()[header::ETAG].to_str().unwrap()));
    assert!(again.bytes().await.unwrap().is_empty());
    assert_eq!(StatusCode::OK, ask("pl", &tag).await.status(), "other words");
}

#[tokio::test]
async fn the_pin_guards_everything_but_the_pages_and_their_words() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    for path in ["/", "/sofa", "/api/texts"] {
        assert_eq!(StatusCode::OK, party.status_of(path).await, "{path}");
    }

    let guarded = ["/api/verify-pin", "/api/library", "/api/state", "/api/controls", "/api/tonight"];
    for path in guarded {
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(path).await, "{path}");
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(&format!("{path}?pin=9999")).await, "{path}");
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(&format!("{path}?pin=")).await, "{path}");
        assert_eq!(StatusCode::OK, party.status_of(&format!("{path}?v=1&pin=1234")).await, "{path}");
    }
    for path in ["audio?id=abba", "preview?id=abba", "rating?id=abba", "words?id=abba", "chorus?id=abba", "numbers"] {
        let path = format!("/api/{path}");
        let path = path.as_str();
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(path).await, "{path}");
    }
    for path in ["/api/rate", "/api/request", "/api/cancel", "/api/background", "/api/control", "/api/evening"] {
        assert_eq!(StatusCode::UNAUTHORIZED, party.sent(path, json!({ "action": "skip" })).await, "{path}");
    }
    assert!(party.app.party.lock().unwrap().background.is_empty());

    let sent = party.post("/api/background", &json!({ "action": "skip" })).header("X-Pin", " 1234 ");
    assert_eq!(StatusCode::NO_CONTENT, sent.send().await.unwrap().status());
}

#[tokio::test]
async fn after_five_wrong_pins_a_phone_waits_whatever_it_asks_for() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    let state = "/api/state?pin=";
    // One count for the guests' routes and the controls, by `?pin=` and by header.
    for path in ["/api/verify-pin?pin=1", "/api/controls?pin=2", "/api/audio?id=abba&pin=3", "/api/verify-pin?pin=1"] {
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(path).await, "{path}");
    }
    let action = || party.post("/api/control", &json!({ "action": "pause" }));
    assert_eq!(StatusCode::UNAUTHORIZED, action().header("X-Pin", "4").send().await.unwrap().status());

    let fifth = party.get(&format!("{state}5")).await;
    assert_eq!((StatusCode::TOO_MANY_REQUESTS, "30"), (fifth.status(), fifth.headers()["retry-after"].to_str().unwrap()));
    party.later_sec.store(29, Ordering::Relaxed);
    let right = party.get(&format!("{state}1234")).await;
    assert_eq!((StatusCode::TOO_MANY_REQUESTS, "1"), (right.status(), right.headers()["retry-after"].to_str().unwrap()));
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, action().header("X-Pin", "1234").send().await.unwrap().status());
    assert!(party.app.commands().is_empty());
    for path in ["/", "/sofa", "/api/texts"] {
        assert_eq!(StatusCode::OK, party.status_of(path).await, "{path}");
    }

    party.later_sec.store(30, Ordering::Relaxed);
    assert_eq!(StatusCode::OK, party.status_of(&format!("{state}1234")).await);
}

/// Only Linux and Windows have more than one address for themselves without being asked.
#[cfg(not(target_os = "macos"))]
#[tokio::test]
async fn a_phone_at_another_address_is_not_held_up() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    for wrong in 0..5 {
        party.status_of(&format!("/api/state?pin={wrong}")).await;
    }
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, party.status_of("/api/state?pin=1234").await);

    let other = uk_http::client().no_proxy().local_address(std::net::IpAddr::from([127, 0, 0, 2])).build().unwrap();
    let answer = other.get(party.url("/api/state?pin=1234")).send().await.unwrap();
    assert_eq!(StatusCode::OK, answer.status());
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, party.status_of("/api/state?pin=1234").await);
}

#[tokio::test]
async fn a_new_pin_ends_the_waiting() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    for wrong in 0..5 {
        party.status_of(&format!("/api/state?pin=wrong{wrong}")).await;
    }
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, party.status_of("/api/state").await);

    party.songbook.regenerate_pin();
    let pin = party.songbook.status().pin;
    assert_eq!(StatusCode::OK, party.status_of(&format!("/api/state?pin={pin}")).await);
}

#[tokio::test]
async fn a_new_pin_counts_at_once() {
    let party = Party::started().await;
    party.songbook.set_pin_enabled(true);
    assert_eq!(StatusCode::OK, party.status_of("/api/state?pin=1234").await);

    party.songbook.regenerate_pin();
    let pin = party.songbook.status().pin;
    assert_eq!(StatusCode::OK, party.status_of(&format!("/api/state?pin={pin}")).await);

    party.songbook.set_pin_enabled(false);
    assert_eq!(StatusCode::OK, party.status_of("/api/state").await);
}

#[tokio::test]
async fn the_catalog_is_packed_and_kept_by_the_phone() {
    let party = Party::started().await;

    let response = party.get("/api/library?v=1").await;
    assert_eq!("gzip", response.headers()[header::CONTENT_ENCODING]);
    assert_eq!("application/json", response.headers()[header::CONTENT_TYPE]);
    assert_eq!("public, max-age=31536000, immutable", response.headers()[header::CACHE_CONTROL]);

    let catalog = party.unpacked("/api/library").await;
    let expected = json!({
        "v": party.app.version.get(),
        "languages": ["english", "Polish", "Swedish"],
        "genres": ["Hip-Hop", "pop", "Rock"],
        "songs": [
            ["abba", "Waterloo", "ABBA", 1974, [0, 2], [1], 0, 0, null, 0, "00000bad"],
            ["queen", "Don't Stop Me Now", "Queen", 1978, [0], [2, 1], 0, 0, null, 0, "9f2c01ab"],
            ["toto", "Africa", "Toto", 0, [], [], 0, 0, null, 0, null],
            ["duet", "Nie pytaj nas <b>\"'&", "Łona & Webber", 2003, [1, 0], [0], 0, 1, ["Freddie Mercury", "David Bowie, the lower voice with a long description <b>&"], 1, "0a1b2c3d"],
        ],
    });
    assert_eq!(expected, catalog);
}

#[tokio::test]
async fn the_catalog_is_built_once_per_version() {
    let party = Party::started().await;
    let ask = || party.status_of("/api/library");
    tokio::join!(ask(), ask(), ask(), ask());
    assert_eq!(1, party.app.catalogs_built.load(Ordering::Relaxed));

    party.app.version.changed();
    ask().await;

    assert_eq!(2, party.app.catalogs_built.load(Ordering::Relaxed));
    assert_eq!(party.app.version.get(), party.json("/api/state").await["libraryVersion"]);
}

#[tokio::test]
async fn a_request_reaches_the_desk_and_comes_back_as_mine() {
    let party = Party::started().await;

    assert_eq!(StatusCode::OK, party.sent("/api/request", asking("abba", "  Anna ")).await);

    let state = party.json(&format!("/api/state?client={CLIENT}")).await;
    let mine =
        json!([{ "id": "1", "songId": "abba", "title": "Waterloo", "artist": "ABBA", "status": "waiting", "canCancel": true }]);
    assert_eq!(mine, state["mine"]);
    assert_eq!(json!([]), party.json("/api/state?client=somebodyelse").await["mine"]);
    assert_eq!("Anna", party.app.party.lock().unwrap().desk.waiting()[0].guest);

    let cancel = |client: &str| party.sent("/api/cancel", json!({ "id": "1", "client": client }));
    assert_eq!(StatusCode::CONFLICT, cancel("somebodyelse").await);
    assert_eq!(StatusCode::OK, cancel(CLIENT).await);
    assert_eq!(StatusCode::CONFLICT, cancel(CLIENT).await);
}

#[tokio::test]
async fn a_refused_request_says_why_in_a_code() {
    let party = Party::started().await;
    party.app.party.lock().unwrap().queue.add(song("toto", "Toto", "Africa"));
    party.sent("/api/request", asking("abba", "Anna")).await;
    let refused = async |song_id: &str, client: &str| {
        let body = json!({ "songId": song_id, "guest": "Bob", "client": client });
        let response = party.post("/api/request", &body).send().await.unwrap();
        assert_eq!(StatusCode::CONFLICT, response.status());
        response.json::<Value>().await.unwrap()
    };

    assert_eq!(json!({ "message": "queued|1" }), refused("toto", CLIENT).await);
    assert_eq!(json!({ "message": "mine" }), refused("abba", CLIENT).await);
    assert_eq!(json!({ "message": "requested_by|Anna" }), refused("abba", "somebodyelse").await);
    assert_eq!(StatusCode::NOT_FOUND, party.sent("/api/request", asking("nothing", "Bob")).await);
    party.songbook.set_requests_open(false);
    assert_eq!(json!({ "message": "closed" }), refused("queen", CLIENT).await);
    assert_eq!(false, party.json("/api/state").await["requestsOpen"]);
}

#[tokio::test]
async fn nonsense_is_a_bad_request() {
    let party = Party::started().await;
    let long = "x".repeat(41);
    for body in [
        json!({}),
        asking("", "Anna"),
        asking("abba", "  "),
        asking("abba", &long),
        json!({ "songId": "abba", "guest": "Anna" }),
        json!({ "songId": "abba", "guest": "Anna", "client": "short" }),
        json!({ "songId": "abba", "guest": "Anna", "client": "not-only-letters" }),
        json!({ "songId": null, "guest": "Anna", "client": CLIENT }),
        json!([]),
    ] {
        assert_eq!(StatusCode::BAD_REQUEST, party.sent("/api/request", body.clone()).await, "{body}");
    }
    assert_eq!(StatusCode::OK, party.sent("/api/request", asking("abba", &"ż".repeat(40))).await);
    assert_eq!(StatusCode::BAD_REQUEST, party.sent("/api/cancel", json!({ "id": "", "client": CLIENT })).await);
    assert_eq!(StatusCode::BAD_REQUEST, party.sent("/api/background", json!({ "action": "explode" })).await);
    assert_eq!(StatusCode::BAD_REQUEST, party.status_of("/api/rating").await);
}

/// Another site can make a guest's browser send a form or plain text here, but not JSON.
#[tokio::test]
async fn only_json_is_taken() {
    let party = Party::started().await;
    for kind in ["text/plain", "application/x-www-form-urlencoded"] {
        let sent = http_client().post(party.url("/api/background"));
        let sent = sent.header(header::CONTENT_TYPE, kind).body(r#"{"action":"skip"}"#);
        assert_eq!(StatusCode::BAD_REQUEST, sent.send().await.unwrap().status(), "{kind}");
    }
    assert!(party.app.party.lock().unwrap().background.is_empty());
}

#[tokio::test]
async fn guests_switch_the_background_music() {
    let party = Party::started().await;
    for action in ["disable", "enable", "skip"] {
        assert_eq!(StatusCode::NO_CONTENT, party.sent("/api/background", json!({ "action": action })).await);
    }
    let heard = [BackgroundAction::Disable, BackgroundAction::Enable, BackgroundAction::Skip];
    assert_eq!(heard, party.app.party.lock().unwrap().background[..]);
}

#[tokio::test]
async fn the_phone_runs_commands_and_hears_why_not() {
    let party = Party::started().await;
    let load = json!({ "action": "load", "songId": "abba" });
    let answer = async |body: &Value| {
        let response = party.post("/api/control", body).send().await.unwrap();
        (response.status(), response.json::<Value>().await.unwrap())
    };

    assert_eq!((StatusCode::OK, json!({ "ok": true, "message": null })), answer(&load).await);
    assert_eq!([GameCommand::Load { song_id: "abba".to_owned() }], party.app.commands()[..]);

    party.app.party.lock().unwrap().refuses = Some("A song is playing".to_owned());
    let refused = json!({ "ok": false, "code": "A song is playing", "message": "A song is playing" });
    assert_eq!((StatusCode::CONFLICT, refused), answer(&load).await);
    assert_eq!(StatusCode::CONFLICT, answer(&json!({ "action": "volume", "value": 3 })).await.0);
    assert_eq!(StatusCode::CONFLICT, answer(&json!({ "action": "requests" })).await.0);
}

#[tokio::test]
async fn the_phone_state_is_never_kept() {
    let party = Party::started().await;
    for path in ["/api/controls", "/api/tonight"] {
        assert_eq!("no-store", party.get(path).await.headers()[header::CACHE_CONTROL], "{path}");
    }
}

#[tokio::test]
async fn the_mix_knob_stands_where_its_gain_is() {
    let party = Party::started().await;
    let player = &party.json("/api/controls").await["players"][0];
    assert_eq!(uk_core::players::mix_scale::to_knob(0.5), player["mixKnob"].as_f64().unwrap());
    assert_eq!("Red, taped", player["name"]);
}

#[tokio::test]
async fn a_restarted_app_has_another_session_and_later_versions() {
    let first = Party::started().await;
    let before = first.json("/api/state").await;
    assert_eq!(before["session"], first.json("/api/state").await["session"]);
    let second = Party::started().await;
    let after = second.json("/api/state").await;

    assert_ne!(before["session"], after["session"]);
    // A phone that has kept version n of an earlier evening must not be given n again for another library.
    assert!(after["libraryVersion"].as_u64() >= before["libraryVersion"].as_u64());
    assert!(before["libraryVersion"].as_u64().unwrap() > 1_700_000_000);
}
