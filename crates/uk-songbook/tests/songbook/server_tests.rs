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
    for path in ["/", "/dj", "/phone.js", "/api/texts", "/api/verify-pin", "/api/dj/verify-pin", "/api/state", "/api/library"] {
        assert_eq!(StatusCode::OK, party.status_of(path).await, "{path}");
    }
    assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/songs").await);
}

#[tokio::test]
async fn pages_come_as_they_are() {
    let party = Party::started().await;
    for (path, kind, page) in [
        ("/", "text/html; charset=utf-8", uk_songbook::pages::GUESTS),
        ("/dj", "text/html; charset=utf-8", uk_songbook::pages::DJ),
        ("/phone.js", "text/javascript; charset=utf-8", uk_songbook::pages::SCRIPT),
    ] {
        let response = party.get(path).await;
        assert_eq!(kind, response.headers()[header::CONTENT_TYPE]);
        assert_eq!(page, response.text().await.unwrap());
    }
}

#[tokio::test]
async fn the_pin_guards_everything_but_the_pages_and_their_words() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    for path in ["/", "/dj", "/phone.js", "/api/texts"] {
        assert_eq!(StatusCode::OK, party.status_of(path).await, "{path}");
    }

    let guarded = ["/api/verify-pin", "/api/library", "/api/state", "/api/dj/verify-pin", "/api/dj/state"];
    for path in guarded {
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(path).await, "{path}");
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(&format!("{path}?pin=9999")).await, "{path}");
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of(&format!("{path}?pin=")).await, "{path}");
        assert_eq!(StatusCode::OK, party.status_of(&format!("{path}?v=1&pin=1234")).await, "{path}");
    }
    assert_eq!(StatusCode::UNAUTHORIZED, party.status_of("/api/audio?id=abba").await);
    for path in ["/api/request", "/api/cancel", "/api/background", "/api/dj/action"] {
        assert_eq!(StatusCode::UNAUTHORIZED, party.sent(path, json!({ "action": "skip" })).await, "{path}");
    }
    assert!(party.app.party.lock().unwrap().background.is_empty());

    let sent = party.post("/api/background", &json!({ "action": "skip" })).header("X-Pin", " 1234 ");
    assert_eq!(StatusCode::NO_CONTENT, sent.send().await.unwrap().status());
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
    let party = Party::started().await;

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
    assert_eq!(StatusCode::BAD_REQUEST, party.status_of("/api/audio").await);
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
    let party = Party::started().await;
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
    let party = Party::started().await;
    assert_eq!(StatusCode::OK, party.sent("/api/dj/action", json!({ "action": "requests", "open": false })).await);

    assert_eq!(false, party.json("/api/dj/state").await["requestsOpen"]);
    assert!(party.saved().requests_closed);
    assert!(party.app.commands().is_empty());
}

#[tokio::test]
async fn the_djs_state_is_never_kept() {
    let party = Party::started().await;
    assert_eq!("no-store", party.get("/api/dj/state").await.headers()[header::CACHE_CONTROL]);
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

#[cfg(unix)]
mod listening {
    use uk_songbook::PhoneAudioSource;

    use super::*;

    async fn party_with(file: &str) -> Party {
        let party = Party::started().await;
        let ffmpeg = party.program("ffmpeg", "ffmpeg.sh");
        let song = party.folder.path().join(file);
        std::fs::write(&song, []).unwrap();
        *party.app.audio.lock().unwrap() = PhoneAudioSource::local(ffmpeg, party.folder.path(), &song);
        party
    }

    fn arguments(party: &Party) -> Vec<String> {
        let arguments = std::fs::read_to_string(party.folder.path().join("arguments")).unwrap();
        arguments.split('\n').map(str::to_owned).collect()
    }

    /// Whether the fake ffmpeg still runs.
    fn is_running(party: &Party) -> bool {
        let pid = std::fs::read_to_string(party.folder.path().join("pid")).unwrap();
        std::process::Command::new("kill").args(["-0", pid.trim()]).output().unwrap().status.success()
    }

    #[tokio::test]
    async fn a_song_comes_as_mp3() {
        let party = party_with("song.mp3").await;

        let response = party.get("/api/audio?id=abba&pin=").await;

        assert_eq!("audio/mpeg", response.headers()[header::CONTENT_TYPE]);
        assert_eq!("private, no-store", response.headers()[header::CACHE_CONTROL]);
        assert_eq!("sound", response.text().await.unwrap());
        let arguments = arguments(&party).join(" ");
        assert!(arguments.starts_with("-nostdin -loglevel quiet -protocol_whitelist file -threads 1 -i /"), "{arguments}");
        assert!(
            arguments.trim_end().ends_with("song.mp3 -map 0:a:0 -map_metadata -1 -ac 2 -c:a libmp3lame -b:a 128k -f mp3 pipe:1")
        );
    }

    #[tokio::test]
    async fn online_songs_are_asked_for_with_their_headers() {
        let party = party_with("song.mp3").await;
        let headers = [("User-Agent", "x"), ("Referer", "y")].map(|(name, value)| (name.to_owned(), value.to_owned()));
        let source = PhoneAudioSource::online(party.folder.path().join("ffmpeg"), "https://example.org/a", headers);
        *party.app.audio.lock().unwrap() = Some(source);

        assert_eq!("sound", party.get("/api/audio?id=abba").await.text().await.unwrap());

        let arguments = arguments(&party);
        assert!(arguments.contains(&"https,http,tls,tcp".to_owned()));
        assert!(arguments.join("\n").contains("-headers\nUser-Agent: x\r\nReferer: y\r\n"), "{arguments:?}");
    }

    #[tokio::test]
    async fn no_sound_is_not_found() {
        let party = Party::started().await;
        assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/audio?id=abba").await);
        assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/audio?id=nothing").await);
    }

    #[tokio::test]
    async fn ffmpeg_ends_when_the_phone_goes_away() {
        let party = party_with("endless.mp3").await;
        let mut response = party.get("/api/audio?id=abba").await;
        assert_eq!("sound", response.chunk().await.unwrap().unwrap());
        assert!(is_running(&party));

        drop(response);

        party.until("ffmpeg has ended", || !is_running(&party)).await;
    }

    #[tokio::test]
    async fn stopping_the_songbook_ends_what_phones_listen_to() {
        let party = party_with("endless.mp3").await;
        let mut response = party.get("/api/audio?id=abba").await;
        response.chunk().await.unwrap();

        let started = std::time::Instant::now();
        party.songbook.stop().await;

        assert!(started.elapsed().as_secs() < 3, "it does not wait for the end of the song");
        party.until("ffmpeg has ended", || !is_running(&party)).await;
    }

    #[tokio::test]
    async fn a_ninth_listener_waits_for_a_free_place() {
        let party = party_with("endless.mp3").await;
        let mut listening = Vec::new();
        for _ in 0..8 {
            listening.push(party.get("/api/audio?id=abba").await);
        }
        let ninth = party.get("/api/audio?id=abba");
        tokio::pin!(ninth);
        let waited = tokio::time::timeout(std::time::Duration::from_millis(200), &mut ninth).await;
        assert!(waited.is_err());

        listening.pop();

        assert_eq!(StatusCode::OK, ninth.await.status());
    }
}
