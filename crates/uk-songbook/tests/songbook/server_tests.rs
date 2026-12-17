//! Not from C#: `SongbookServer` has no tests there.

use std::sync::atomic::Ordering;

use serde_json::{Value, json};
use uk_http::reqwest::{StatusCode, header};
use uk_songbook::{BackgroundAction, DjCommand};

use crate::fake_app::song;
use crate::party::{CLIENT, Party, http_client};

fn asking(song_id: &str, guest: &str) -> Value {
    json!({ "songId": song_id, "guest": guest, "client": CLIENT })
}

#[tokio::test]
async fn an_open_party_needs_no_pin() {
    let party = Party::started().await;
    for path in ["/", "/dj", "/phone.js", "/songbook-search.js", "/api/texts", "/api/verify-pin", "/api/state", "/api/library"] {
        assert_eq!(StatusCode::OK, party.status_of(path).await, "{path}");
    }
    assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/songs").await);
}

/// Everybody on the Wi-Fi could command the app (D19). 403 and not 401: there is no PIN to ask for.
#[tokio::test]
async fn without_a_pin_nobody_is_the_dj() {
    for blank in [false, true] {
        let party = Party::with(|document| {
            if blank {
                (document.pin_enabled, document.pin) = (true, " ".to_owned());
            }
        });
        let party = party.start().await;
        for path in ["/api/dj/verify-pin", "/api/dj/state", "/api/dj/sessions", "/api/dj/sessions/3"] {
            for query in ["", "?pin=", "?pin=1234"] {
                assert_eq!(StatusCode::FORBIDDEN, party.status_of(&format!("{path}{query}")).await, "{path}{query}");
            }
        }
        for action in [json!({ "action": "skip-forward" }), json!({ "action": "requests", "open": false }), json!({})] {
            assert_eq!(StatusCode::FORBIDDEN, party.sent("/api/dj/action", action.clone()).await, "{action}");
        }
        assert!(party.app.commands().is_empty() && party.songbook.status().requests_open);
    }
}

#[tokio::test]
async fn the_djs_phone_is_out_at_once_when_the_pin_goes() {
    let party = Party::on_the_djs_phone().await;
    assert_eq!(StatusCode::OK, party.status_of("/api/dj/state").await);

    party.songbook.set_pin_enabled(false);
    assert_eq!(StatusCode::FORBIDDEN, party.status_of("/api/dj/state").await);

    party.songbook.set_pin_enabled(true);
    assert_eq!(StatusCode::OK, party.status_of("/api/dj/state").await);
    party.songbook.regenerate_pin();
    assert_eq!(party.songbook.status().pin != "1234", party.status_of("/api/dj/state").await == StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn pages_come_as_they_are() {
    let party = Party::started().await;
    for (path, kind, page) in [
        ("/", "text/html; charset=utf-8", uk_songbook::pages::GUESTS),
        ("/dj", "text/html; charset=utf-8", uk_songbook::pages::DJ),
        ("/phone.js", "text/javascript; charset=utf-8", uk_songbook::pages::SCRIPT),
        ("/songbook-search.js", "text/javascript; charset=utf-8", uk_songbook::pages::SEARCH),
    ] {
        let response = party.get(path).await;
        assert_eq!(kind, response.headers()[header::CONTENT_TYPE]);
        assert_eq!(page, response.text().await.unwrap());
    }
}

#[tokio::test]
async fn the_pin_guards_everything_but_the_pages_and_their_words() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    for path in ["/", "/dj", "/phone.js", "/songbook-search.js", "/api/texts"] {
        assert_eq!(StatusCode::OK, party.status_of(path).await, "{path}");
    }

    let guarded = [
        "/api/verify-pin",
        "/api/library",
        "/api/state",
        "/api/dj/verify-pin",
        "/api/dj/state",
        "/api/dj/sessions",
        "/api/dj/sessions/3",
    ];
    for path in guarded {
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(path).await, "{path}");
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(&format!("{path}?pin=9999")).await, "{path}");
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(&format!("{path}?pin=")).await, "{path}");
        assert_eq!(StatusCode::OK, party.status_of(&format!("{path}?v=1&pin=1234")).await, "{path}");
    }
    for path in ["/api/audio?id=abba", "/api/preview?id=abba", "/api/rating?id=abba"] {
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(path).await, "{path}");
    }
    for path in ["/api/rate", "/api/request", "/api/cancel", "/api/background", "/api/dj/action"] {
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
    // One count for the guests' routes and the DJ's, by `?pin=` and by header.
    for path in ["/api/verify-pin?pin=1", "/api/dj/state?pin=2", "/api/audio?id=abba&pin=3", "/api/verify-pin?pin=1"] {
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(path).await, "{path}");
    }
    let action = || party.post("/api/dj/action", &json!({ "action": "skip-forward" }));
    assert_eq!(StatusCode::UNAUTHORIZED, action().header("X-Pin", "4").send().await.unwrap().status());

    let fifth = party.get(&format!("{state}5")).await;
    assert_eq!((StatusCode::TOO_MANY_REQUESTS, "30"), (fifth.status(), fifth.headers()["retry-after"].to_str().unwrap()));
    party.later_sec.store(29, Ordering::Relaxed);
    let right = party.get(&format!("{state}1234")).await;
    assert_eq!((StatusCode::TOO_MANY_REQUESTS, "1"), (right.status(), right.headers()["retry-after"].to_str().unwrap()));
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, action().header("X-Pin", "1234").send().await.unwrap().status());
    assert!(party.app.commands().is_empty());
    for path in ["/", "/dj", "/phone.js", "/api/texts"] {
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
        "languages": ["English"],
        "genres": ["Pop", "Rock"],
        "songs": [
            ["abba", "Waterloo", "ABBA", 0, [], [], 0, 0, null, 0],
            ["queen", "Don't Stop Me Now", "Queen", 1978, [0], [1, 0], 0, 0, null, 0],
            ["toto", "Africa", "Toto", 0, [], [], 0, 0, null, 0],
            ["duet", "Nie pytaj nas <b>\"'&", "Łona & Webber", 0, [], [], 0, 1, null, 1],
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
async fn a_request_reaches_the_dj_and_comes_back_as_mine() {
    let party = Party::on_the_djs_phone().await;

    assert_eq!(StatusCode::OK, party.sent("/api/request", asking("abba", "  Anna ")).await);

    let state = party.json(&format!("/api/state?client={CLIENT}")).await;
    let mine =
        json!([{ "id": "1", "songId": "abba", "title": "Waterloo", "artist": "ABBA", "status": "waiting", "canCancel": true }]);
    assert_eq!(mine, state["mine"]);
    assert_eq!(json!([]), party.json("/api/state?client=somebodyelse").await["mine"]);
    assert_eq!("Anna", party.json("/api/dj/state").await["requests"][0]["guest"]);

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
async fn the_dj_page_runs_commands_and_hears_why_not() {
    let party = Party::on_the_djs_phone().await;
    let load = json!({ "action": "load", "songId": "abba" });
    let answer = async |body: &Value| {
        let response = party.post("/api/dj/action", body).send().await.unwrap();
        (response.status(), response.json::<Value>().await.unwrap())
    };

    assert_eq!((StatusCode::OK, json!({ "ok": true, "message": null })), answer(&load).await);
    assert_eq!([DjCommand::Load { song_id: "abba".to_owned() }], party.app.commands()[..]);

    party.app.party.lock().unwrap().refuses = Some("A song is playing".to_owned());
    let refused = json!({ "ok": false, "message": "A song is playing" });
    assert_eq!((StatusCode::CONFLICT, refused), answer(&load).await);
    assert_eq!(StatusCode::CONFLICT, answer(&json!({ "action": "gain", "value": 3 })).await.0);
    assert_eq!(StatusCode::CONFLICT, answer(&json!({ "action": "requests" })).await.0);
}

#[tokio::test]
async fn the_dj_page_switches_requests_for_good() {
    let party = Party::on_the_djs_phone().await;
    assert_eq!(StatusCode::OK, party.sent("/api/dj/action", json!({ "action": "requests", "open": false })).await);

    assert_eq!(false, party.json("/api/dj/state").await["requestsOpen"]);
    assert!(party.saved().requests_closed);
    assert!(party.app.commands().is_empty());
}

#[tokio::test]
async fn the_djs_state_is_never_kept() {
    let party = Party::on_the_djs_phone().await;
    for path in ["/api/dj/state", "/api/dj/sessions", "/api/dj/sessions/3"] {
        assert_eq!("no-store", party.get(path).await.headers()[header::CACHE_CONTROL], "{path}");
    }
}

#[tokio::test]
async fn the_dj_looks_at_the_sessions() {
    let party = Party::on_the_djs_phone().await;
    let session = json!({ "id": 3, "name": "Birthday", "startedAt": "2026-12-17T20:00:00Z", "endedAt": null, "songs": 1 });
    assert_eq!(json!({ "sessions": [session] }), party.json("/api/dj/sessions").await);
    assert_eq!(session, party.json("/api/dj/sessions/3").await["session"]);
    assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/dj/sessions/4").await);
    assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/dj/sessions/last").await);
}

#[tokio::test]
async fn the_mix_knob_stands_where_its_gain_is() {
    let party = Party::on_the_djs_phone().await;
    let player = &party.json("/api/dj/state").await["players"][0];
    assert_eq!(uk_core::players::mix_scale::to_knob(0.5), player["mixKnob"].as_f64().unwrap());
    assert_eq!("Anna", player["singerName"]);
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
