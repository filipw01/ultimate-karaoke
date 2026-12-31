//! The one page of the sofa (step S3) against the server, read out of the page itself, so neither can
//! change without the other. What it does in a browser: `tools/sofa_check.py`.

use std::collections::BTreeSet;

use regex::Regex;
use serde_json::{Value, json};
use uk_core::players::{MicCheck, NameRefused, NextSinger, Who, plan_mics};
use uk_http::reqwest::StatusCode;
use uk_songbook::making::Reason;
use uk_songbook::{MicRefused, SingerRefused, pages};

use crate::party::{CLIENT, Party, languages};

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

/// Ania holds microphone 1, somebody without a name 3; the next song is Ania's, and the TV heard her in another one.
fn microphones_in_use(party: &Party) {
    let mics = &mut party.app.party.lock().unwrap().mics;
    mics.now[0].holder = Some(Who::Name("Ania".to_owned()));
    mics.now[2].holder = Some(Who::Voice(3));
    let ania = NextSinger { who: Who::Name("Ania".to_owned()), voice: None };
    let mut check = MicCheck::new(plan_mics(&[ania], &mics.now));
    let ania = check.plan.takes[0].mic.unwrap();
    let free = (1..=3).find(|mic| check.plan.takes.iter().all(|take| take.mic != Some(*mic))).unwrap();
    check.voice_in(free);
    assert_eq!(Some(free), check.plan.mic_of(&Who::Name("Ania".to_owned())), "swapped from {ania}");
    mics.next = Some(check);
}

#[tokio::test]
async fn the_page_is_served_and_every_address_it_asks_for_is_there() {
    let party = evening().await;
    assert_eq!(StatusCode::OK, party.status_of("/").await);

    let mut asked = all(r#"(?:call|fetch|ask|sendBeacon)\('(/[a-z/-]*)"#, pages::SOFA);
    asked.extend(all(r#"src="(/[a-z./-]*)""#, pages::SOFA));
    asked.extend(all(r"src:'(/[a-z./-]*)'", pages::SOFA));
    asked.extend(all(r"= '(/api/[a-z]+)\?' \+", pages::SOFA));

    assert!(asked.remove("/songbook-search.js"), "the server puts it into the page");

    let expected = [
        "/api/audio",
        "/api/background",
        "/api/chorus",
        "/api/control",
        "/api/controls",
        "/api/cover",
        "/api/cover-color",
        "/api/evening",
        "/api/library",
        "/api/make",
        "/api/mic-check",
        "/api/mics",
        "/api/numbers",
        "/api/opened",
        "/api/queue",
        "/api/rate",
        "/api/room",
        "/api/singers",
        "/api/state",
        "/api/texts",
        "/api/tonight",
        "/api/verify-pin",
        "/api/words",
        "/sofa-eight.js",
        "/sofa-phone.js",
    ];
    assert_eq!(BTreeSet::from(expected.map(str::to_owned)), asked);
    let sent_to = ["mic-check", "room", "make", "singers", "queue", "mics", "control", "background", "evening", "rate", "opened"];
    for path in asked {
        let status = if sent_to.iter().any(|name| path == format!("/api/{name}")) {
            let status = party.sent(&format!("{path}?pin=1234"), json!({})).await;
            if status == StatusCode::CONFLICT && path == "/api/control" { StatusCode::BAD_REQUEST } else { status }
        } else {
            party.status_of(&format!("{path}?pin=1234")).await
        };
        // Without a song there is no sound and no cover.
        let of_a_song = ["/api/audio", "/api/cover", "/api/cover-color"].contains(&path.as_str());
        let is_there = status == StatusCode::BAD_REQUEST || (of_a_song && status == StatusCode::NOT_FOUND);
        assert!(status.is_success() || is_there, "{path} {status}");
    }

    // The letters are asked for by family and part, before any PIN.
    assert!(pages::SOFA.contains("`url(/fonts/${file}${part}.woff2)`"), "the page's fonts");
    for file in all(r"\['(?:Figtree|Bricolage)', '(\w+)'\]", pages::SOFA) {
        for part in ["", "-ext"] {
            assert_eq!(StatusCode::OK, party.status_of(&format!("/fonts/{file}{part}.woff2")).await, "{file}{part}");
        }
    }
}

#[tokio::test]
async fn the_page_gets_every_field_it_reads() {
    let party = evening().await;
    microphones_in_use(&party);
    let choice = json!({ "action": "difficulty", "name": "Tomek", "difficulty": "Hard" });
    assert_eq!(StatusCode::OK, party.sent("/api/singers?pin=1234", choice).await);
    let state = party.json(&format!("/api/state?pin=1234&client={CLIENT}")).await;

    assert_eq!(Vec::<String>::new(), missing(all(r"\bstate\.(\w+)", pages::SOFA), &state));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bsinger\.(\w+)", pages::SOFA), &state["singers"][1]));
    assert_eq!(Vec::<String>::new(), missing(all(r"[^\w-]mic\.(\w+)", pages::SOFA), &state["mics"][0]));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bmine\.(\w+)", pages::SOFA), &state["next"]["takes"][0]));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bask\.(\w+)", pages::SOFA), &state["askMine"]));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bplan\?*\.(\w+)", pages::SOFA), &state["next"]));
    assert_eq!(Vec::<String>::new(), missing(all(r"\btake\.(\w+)", pages::SOFA), &state["next"]["takes"][0]));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bcard\.(\w+)", pages::SOFA), &state["rating"]));

    let queen = json!({ "action": "add", "songId": "queen", "singers": [{ "name": "Ania" }], "client": CLIENT });
    assert_eq!(StatusCode::OK, party.sent("/api/queue?pin=1234", queen).await);
    let controls = party.json(&format!("/api/controls?pin=1234&client={CLIENT}")).await;
    let mut read = all(r"\bc\.(\w+)", pages::SOFA);
    read.extend(all(r"[\s(!]controls\.(\w+)", pages::SOFA));
    assert_eq!(Vec::<String>::new(), missing(read, &controls));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bswitches\.(\w+)", pages::SOFA), &controls["switches"]));
    assert_eq!(Vec::<String>::new(), missing(all(r"\btime\.(\w+)", pages::SOFA), &controls["time"]));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bplayer\.(\w+)", pages::SOFA), &controls["players"][0]));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bqueued\.(\w+)", pages::SOFA), &controls["queue"][0]));
    assert_eq!(json!([{ "name": "Ania" }]), controls["singers"]["queen"]);

    let tonight = party.json("/api/tonight?pin=1234").await;
    assert_eq!(Vec::<String>::new(), missing(all(r"\btonight\.(\w+)", pages::SOFA), &tonight));
    assert_eq!(Vec::<String>::new(), missing(all(r"\branked\.(\w+)", pages::SOFA), &tonight["singers"][0]));
    let over: Value =
        party.post("/api/evening?pin=1234", &json!({ "action": "end" })).send().await.unwrap().json().await.unwrap();
    assert_eq!(Vec::<String>::new(), missing(all(r"\bover\.(\w+)", pages::SOFA), &over));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bwho\.(songs|average)\b", pages::SOFA), &over["singers"][0]));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bsung\.(\w+)", pages::SOFA), &over["songs"][0]));
    let sung = &tonight["songs"][0];
    let mut read = all(r"[\s(!]song\.(\w+)", pages::SOFA);
    read.remove("singers");
    assert_eq!(Vec::<String>::new(), missing(read, sung));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bone\.(share|score|playerId)\b", pages::SOFA), &sung["singers"][0]));
    assert_eq!(json!("Ania"), state["me"]);

    let catalog = party.unpacked("/api/library?v=1").await;
    let row = catalog["songs"][0].as_array().unwrap().len();
    for column in all(r"\bsong\[(\d+)\]", pages::SOFA) {
        assert!(column.parse::<usize>().unwrap() < row, "column {column}");
    }
    let duet = catalog["songs"].as_array().unwrap().iter().find(|song| song[0] == "duet").unwrap();
    assert_eq!(json!(1), duet[9], "the page reads a duet from column 9");
}

/// What the page sends to the TV, with a body as it sends it. "load-next" and "load-queue" are gone from the page: "Start" and
/// "Sing now" load and start in one step ("sing-now").
const CONTROLS: [(&str, &str); 26] = [
    ("sing-now", r#"{ "songId": "queen", "confirmBlacklisted": false }"#),
    ("cancel-start", r#"{ "startId": "gone" }"#),
    ("move-next", r#"{ "songId": "queen" }"#),
    ("move-to", r#"{ "songId": "queen", "before": null }"#),
    ("move-up", r#"{ "songId": "queen" }"#),
    ("move-down", r#"{ "songId": "queen" }"#),
    ("remove-queue", r#"{ "songId": "queen" }"#),
    ("play", "{}"),
    ("pause", "{}"),
    ("resume", "{}"),
    ("restart", "{}"),
    ("skip-song", "{}"),
    ("skip-lyrics", "{}"),
    ("close-result", "{}"),
    ("seek-to", r#"{ "value": 42 }"#),
    ("instrumental-gain", r#"{ "value": 0.5 }"#),
    ("vocals-gain", r#"{ "value": 0.5 }"#),
    ("mic-mix", r#"{ "playerId": 1, "value": 0.5 }"#),
    ("speed", r#"{ "value": 1.25 }"#),
    ("lyrics-hiding", r#"{ "value": 4 }"#),
    ("duet-voices", r#"{ "voice1PlayerIds": [1], "voice2PlayerIds": [] }"#),
    ("speed-round", r#"{ "enabled": true }"#),
    ("hide-notes", r#"{ "enabled": true }"#),
    ("hide-points", r#"{ "enabled": true }"#),
    ("keep", r#"{ "enabled": true }"#),
    ("volume", r#"{ "value": 0.7 }"#),
];

#[tokio::test]
async fn every_control_the_page_sends_is_understood() {
    let party = evening().await;
    let queen = json!({ "action": "add", "songId": "queen", "singers": [{ "name": "Ania" }], "client": CLIENT });

    for (action, body) in CONTROLS {
        // "Sing now" and "Remove" take it out of the queue; there is one at a time.
        if body.contains("queen") {
            assert!(party.sent("/api/queue?pin=1234", queen.clone()).await.is_success());
        }
        let mut body: Value = serde_json::from_str(body).unwrap();
        body["action"] = json!(action);
        // Understood, and too late: no such start counts down.
        let answer = if action == "cancel-start" { StatusCode::CONFLICT } else { StatusCode::OK };
        assert_eq!(answer, party.sent("/api/control?pin=1234", body).await, "{action}");
    }
}

#[tokio::test]
async fn every_action_the_page_sends_is_understood() {
    let party = evening().await;
    let mut actions = all(r"action:'([\w-]+)'", pages::SOFA);
    actions.extend(all(r"answerMine\('(\w+)'\)", pages::SOFA));
    actions.extend(all(r"flip\(this, '([\w-]+)'\)", pages::SOFA));
    actions.extend(all(r"action:c\.canPause \? '(\w+)'", pages::SOFA));
    actions.extend(all(r"action:c\.canPause \? '\w+' : '(\w+)'", pages::SOFA));
    let mut expected = BTreeSet::from(
        ["difficulty", "add", "join", "claim", "remove", "rename", "take", "pass", "give", "name", "mine", "not_mine"]
            .map(str::to_owned),
    );
    expected.extend(["search", "start", "singers", "status", "stop", "retry"].map(str::to_owned));
    expected.extend(["read", "openTv", "change"].map(str::to_owned));
    expected.extend(["begin", "sample", "measure", "cancel", "save"].map(str::to_owned));
    expected.insert("end".to_owned());
    expected.extend(CONTROLS.map(|(action, _)| action.to_owned()));
    assert_eq!(expected, actions);

    // In this order: Zosia comes, Ania becomes Anna, Tomek becomes Tomasz and goes.
    for (action, name) in [("add", "Zosia"), ("join", "Anna"), ("rename", "Tomek"), ("remove", "Tomasz")] {
        let body = json!({ "action": action, "client": CLIENT, "name": name, "new": "Tomasz" });
        assert_eq!(StatusCode::OK, party.sent("/api/singers?pin=1234", body).await, "{action}");
    }

    let choice = json!({"action":"difficulty","name":"Anna","difficulty":"Medium"});
    assert_eq!(StatusCode::OK, party.sent("/api/singers?pin=1234", choice).await);
    assert_eq!("Medium", party.json("/api/state?pin=1234").await["singers"][0]["difficulty"]);
    // Anna takes 2 and passes it to Zosia; the voice in 3 is Ola; Anna's swap is hers, then a second one is not.
    microphones_in_use(&party);
    for body in [
        json!({ "action": "take", "mic": 2, "name": "Anna" }),
        json!({ "action": "pass", "mic": 2, "to": { "name": "Zosia" } }),
        json!({ "action": "give", "mic": 1, "name": "Kasia" }),
        json!({ "action": "name", "mic": 3, "name": "Ola" }),
    ] {
        assert_eq!(StatusCode::OK, party.sent("/api/mics?pin=1234", body.clone()).await, "{body}");
    }
    for action in ["mine", "not_mine"] {
        microphones_in_use(&party);
        let body = json!({ "action": action, "name": "Ania" });
        assert_eq!(StatusCode::OK, party.sent("/api/mics?pin=1234", body).await, "{action}");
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
    keys.remove("sofa.mic_");
    keys.remove("sofa.hide_");
    keys.remove("sofa.make_");
    keys.remove("sofa.make_why_");
    let reasons = Reason::ALL.into_iter().filter(|reason| *reason != Reason::Other);
    keys.extend(reasons.map(|reason| format!("sofa.make_why_{}", serde_json::to_value(reason).unwrap().as_str().unwrap())));
    keys.extend(
        ["download", "split", "words", "notes", "check", "queued", "stopped", "failed", "busy", "gone", "later"]
            .map(|v| format!("sofa.make_{v}")),
    );
    keys.remove("sofa.room_");
    keys.extend(
        [
            "microphones",
            "sound",
            "game",
            "video",
            "songs",
            "online",
            "phones",
            "making",
            "language",
            "shortcuts",
            "log",
            "later",
            "busy",
            "changed",
            "failed",
        ]
        .map(|v| format!("sofa.room_{v}")),
    );
    keys.remove("difficulty.");
    keys.extend(["Easy", "Medium", "Hard"].map(|v| format!("difficulty.{v}")));
    keys.remove("sofa.group_");
    keys.extend(["title", "artist", "other"].map(|group| format!("sofa.group_{group}")));
    keys.extend(all(r"slider\('([\w.]+)'", pages::SOFA));
    // The short names are the TV app's (`packages/sofa/src/room.ts`).
    keys.extend((0..=5).flat_map(|step| [format!("sofa.hide_{step}"), format!("sofa.hide_{step}_about")]));
    // Including alternatives inside a conditional, such as play/pause and added/added_next.
    keys.extend(all(r"'(sofa\.\w*[a-z0-9])'", pages::SOFA));
    keys.extend(["gone", "unknown_singer", "unknown_mic", "singers", "later"].map(|code| format!("sofa.queue_{code}")));
    let codes = [NameRefused::Empty, NameRefused::Taken, NameRefused::MicName].map(SingerRefused::Name);
    let codes = codes.into_iter().chain([SingerRefused::Unknown, SingerRefused::HasPhone, SingerRefused::Later]);
    keys.extend(codes.map(|code| format!("sofa.refused_{code}")));
    keys.extend([MicRefused::Named, MicRefused::NoSwap, MicRefused::Later].map(|code| format!("sofa.mic_{code}")));

    // A refusal from the desktop backend is already a complete text key.
    keys.insert("sofa.no_song_runs".into());
    // counted(): the plural forms of a text with a count
    for counted in all(r"counted\('([\w.]+)'", pages::SOFA) {
        keys.extend(["", "_one", "_few"].map(|form| format!("{counted}{form}")));
    }
    keys.remove("sofa.evening_");
    keys.extend(["in_song", "failed"].map(|code| format!("sofa.evening_{code}")));
    // From uk-app, for a phone that tapped too late.
    keys.insert("sofa.result_closed".into());
    let read = party.post("/api/room", &json!({"action":"read"})).send().await.unwrap().json::<Value>().await.unwrap();
    for section in read.as_array().unwrap() {
        for row in section["rows"].as_array().unwrap() {
            keys.insert(row["label"].as_str().unwrap().into());
            if let Some(choices) = row["choices"].as_array() {
                keys.extend(choices.iter().filter_map(|choice| choice["key"].as_str().map(str::to_owned)));
            }
        }
    }

    for lang in ["en", "pl"] {
        // Check the sources too: /api/texts falls back to English for a missing Polish translation.
        let source: Value = serde_json::from_slice(&std::fs::read(languages().join(format!("{lang}.json"))).unwrap()).unwrap();
        let unused: Vec<_> =
            source.as_object().unwrap().keys().filter(|key| key.starts_with("sofa.") && !keys.contains(*key)).collect();
        assert!(unused.is_empty(), "{lang} unused: {unused:?}");
        for key in &keys {
            assert!(source[key].as_str().is_some_and(|text| !text.trim().is_empty()), "{lang} missing: {key}");
        }
        let answer = party.json(&format!("/api/texts?lang={lang}")).await;
        assert_eq!(lang, answer["lang"]);
        let texts = answer["texts"].as_object().unwrap();
        let missing: Vec<&String> = keys.iter().filter(|key| !texts.contains_key(*key)).collect();
        assert!(missing.is_empty(), "{lang}: {missing:?}");
    }
}

/// The script for more than four microphones reads what the server sends, and says what the languages have for it.
#[tokio::test]
async fn the_script_for_eight_gets_every_field_and_text_it_reads() {
    let party = evening().await;
    microphones_in_use(&party);
    let state = party.json("/api/state").await;
    assert_eq!(Vec::<String>::new(), missing(all(r"\bstate\.(\w+)", pages::EIGHT), &state));
    assert_eq!(Vec::<String>::new(), missing(all(r"\btake\.(\w+)", pages::EIGHT), &state["next"]["takes"][0]));
    let controls = party.json(&format!("/api/controls?pin=1234&client={CLIENT}")).await;
    assert_eq!(Vec::<String>::new(), missing(all(r"\bplayer\.(\w+)", pages::EIGHT), &controls["players"][0]));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bcontrols\.(\w+)", pages::EIGHT), &controls));

    let mut keys = all(r"'(eight\.\w*[a-z0-9])'", pages::EIGHT);
    keys.extend(["bottom", "top", "second", "third"].map(|row| format!("eight.row_{row}")));
    keys.extend(["full", "left", "middle", "right"].map(|side| format!("eight.side_{side}")));
    keys.insert("eight.and_others_few".into());
    keys.extend(["_one", "_few"].map(|form| format!("eight.people{form}")));
    for lang in ["en", "pl"] {
        let source: Value = serde_json::from_slice(&std::fs::read(languages().join(format!("{lang}.json"))).unwrap()).unwrap();
        let there =
            source.as_object().unwrap().iter().filter(|(key, text)| key.starts_with("eight.") && text.as_str() != Some(""));
        assert_eq!(keys, there.map(|(key, _)| key.clone()).collect(), "{lang}");
    }
}

/// The script for a phone as a microphone says what the languages have for it.
#[test]
fn the_script_for_a_phone_as_a_microphone_has_its_texts() {
    let mut keys = all(r"'(phone\.\w*[a-z])'", pages::PHONE);
    keys.extend([1, 2, 3].map(|step| format!("phone.iphone_{step}")));
    keys.extend([1, 2].map(|step| format!("phone.android_{step}")));
    // Named by the TV's refusals
    keys.extend(["phone.full", "phone.port"].map(String::from));
    // By the kind of phone
    keys.extend(
        ["iphone", "android"].iter().flat_map(|phone| ["", "_1", "_2"].map(|step| format!("phone.refused_{phone}{step}"))),
    );
    for lang in ["en", "pl"] {
        let source: Value = serde_json::from_slice(&std::fs::read(languages().join(format!("{lang}.json"))).unwrap()).unwrap();
        let there =
            source.as_object().unwrap().iter().filter(|(key, text)| key.starts_with("phone.") && text.as_str() != Some(""));
        assert_eq!(keys, there.map(|(key, _)| key.clone()).collect(), "{lang}");
    }
}

#[test]
fn the_page_knows_no_way_over_the_internet_and_only_plays_a_song_somebody_listens_to() {
    let page = pages::SOFA.to_lowercase();
    // "Listen": one player for the whole page, so nothing can sound twice.
    assert_eq!(1, page.matches("new audio(").count());
    for word in ["https://", "http://", "<audio", "<video", "<iframe", "audiocontext", "getusermedia", "mediarecorder"] {
        assert!(!page.contains(word), "{word}");
    }
}

#[tokio::test]
async fn microphone_checks_require_room_access_and_never_accept_a_delay() {
    let party = Party::with(|d| d.pin_enabled = true).start().await;
    let start = json!({"action":"begin","id":1});
    assert_eq!(party.sent("/api/mic-check", start.clone()).await, StatusCode::UNAUTHORIZED);
    let path = "/api/mic-check?pin=1234";
    assert_eq!(party.sent(path, start).await, StatusCode::CONFLICT);
    let forged = json!({"action":"save","token":1,"db":0,"measured":true,"delay_ms":100});
    assert_eq!(party.sent(path, forged).await, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn making_needs_the_pin_and_valid_input() {
    let party = Party::with(|d| d.pin_enabled = true).start().await;
    let search = json!({"action":"search","query":"Home Song"});
    assert_eq!(party.sent("/api/make", search).await, StatusCode::UNAUTHORIZED);
    for bad in [
        json!({"action":"search","query":" "}),
        json!({"action":"start","source":"fixture","client":CLIENT,"words":" "}),
        json!({"action":"stop","id":""}),
        json!({"action":"retry","id":"one","words":" "}),
    ] {
        assert_eq!(party.sent("/api/make?pin=1234", bad).await, StatusCode::BAD_REQUEST);
    }
    assert_eq!(party.sent("/api/make?pin=1234", json!({"action":"status","id":"gone"})).await, StatusCode::CONFLICT);
}

#[tokio::test]
async fn room_only_accepts_settings_on_offer_and_every_label_is_translated() {
    let party = Party::with(|d| d.pin_enabled = true).start().await;
    let path = "/api/room?pin=1234";
    let read = json!({"action":"read"});
    assert_eq!(party.sent("/api/room", read.clone()).await, StatusCode::UNAUTHORIZED);
    let sections: Value = party.post(path, &read).send().await.unwrap().json().await.unwrap();
    for lang in ["en", "pl"] {
        let words = party.json(&format!("/api/texts?lang={lang}")).await;
        let has = |key: &str| assert!(words["texts"][key].is_string(), "{lang} {key}");
        for section in sections.as_array().unwrap() {
            for row in section["rows"].as_array().unwrap() {
                has(row["label"].as_str().unwrap());
                if let Some(choices) = row["choices"].as_array() {
                    for key in choices.iter().filter_map(|item| item["key"].as_str()) {
                        has(key)
                    }
                }
            }
        }
    }
    let change = |id: &str, value: Value| json!({"action":"change","page":"microphones","id":id,"value":value});
    for (id, value) in
        [("1.room_color", json!("brown")), ("1.room_delay", json!(501)), ("1.room_gate", json!(true)), ("unknown", json!(null))]
    {
        assert_eq!(party.sent(path, change(id, value)).await, StatusCode::CONFLICT);
    }
    assert_eq!(party.sent(path, change("1.room_mic_name", json!("Gold"))).await, StatusCode::OK);
    assert_eq!(party.json("/api/state?pin=1234").await["mics"][0]["name"], "Gold");
    assert_eq!(party.sent(path, json!({"action":"openTv"})).await, StatusCode::OK);
    assert!(party.app.party.lock().unwrap().tv_settings);
}
