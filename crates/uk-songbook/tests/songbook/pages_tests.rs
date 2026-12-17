//! Not from C#. Reads the calls, fields, texts and commands out of the pages' own JavaScript and checks the server has
//! them, so neither can change without the other.

use std::collections::BTreeSet;

use regex::Regex;
use serde_json::{Map, Value, json};
use uk_http::reqwest::StatusCode;
use uk_songbook::{ClipInput, PhoneAudio, PhoneTrack, Preview, pages};

use crate::fake_app::song;
use crate::party::{CLIENT, Party};

fn all(pattern: &str, page: &str) -> BTreeSet<String> {
    let found = Regex::new(pattern).unwrap();
    let found: BTreeSet<String> = found.captures_iter(page).map(|c| c[1].to_owned()).collect();
    assert!(!found.is_empty(), "{pattern} finds nothing");
    found
}

fn part<'a>(page: &'a str, from: &str, to: &str) -> &'a str {
    let rest = &page[page.find(from).unwrap()..];
    &rest[..rest.find(to).unwrap()]
}

fn missing(fields: BTreeSet<String>, answer: &Value) -> Vec<String> {
    let answer = answer.as_object().unwrap();
    fields.into_iter().filter(|field| !answer.contains_key(field)).collect()
}

/// A party with something in every list, and the sound of "abba".
async fn busy_party() -> Party {
    let party = Party::on_the_djs_phone().await;
    let file = party.folder.path().join("abba.mp3");
    std::fs::write(&file, "sound").unwrap();
    party.app.previews.lock().unwrap().insert("abba".to_owned(), Preview::Ready(file.clone()));
    *party.app.audio.lock().unwrap() = PhoneAudio::Track(PhoneTrack {
        ffmpeg: "ffmpeg".into(),
        inputs: vec![ClipInput::File(file)],
        duration_sec: 1.0,
        tag: "\"1\"".to_owned(),
        direct_type: Some("audio/mpeg"),
        on_no_sound: None,
    });
    party.app.party.lock().unwrap().queue.add(song("toto", "Toto", "Africa"));
    let asked = json!({ "songId": "abba", "guest": "Anna", "client": CLIENT });
    assert_eq!(StatusCode::OK, party.sent("/api/request", asked).await);
    party
}

/// The addresses a page asks for, and whether it sends something there.
fn calls(page: &str) -> BTreeSet<(String, bool)> {
    let call = Regex::new(r#"(?:(?:fetch|api|request)\(|url = |src=|href=)['"](/[a-z./-]*)"#).unwrap();
    let calls = call.captures_iter(page).map(|found| {
        let statement = &page[found.get(0).unwrap().start()..];
        let statement = &statement[..statement.find(';').unwrap_or(statement.len())];
        (found[1].to_owned(), Regex::new("method: ?'POST'").unwrap().is_match(statement))
    });
    calls.collect()
}

#[tokio::test]
async fn every_address_the_pages_ask_for_is_there() {
    let party = busy_party().await;
    let mut asked = BTreeSet::new();
    for page in [pages::GUESTS, pages::DJ, pages::SCRIPT] {
        asked.extend(calls(page));
    }

    for (path, is_post) in &asked {
        // 400: it wants to know more. 404 and 405 would say there is nothing like it.
        let status = match path.as_str() {
            _ if *is_post => party.sent(path, json!({})).await,
            "/api/dj/sessions/" => party.status_of("/api/dj/sessions/3").await,
            path => party.status_of(&format!("{path}?id=abba")).await,
        };
        let is_there = status.is_success() || status == StatusCode::BAD_REQUEST || path == "/api/dj/action";
        assert!(is_there, "{path} {status}");
    }
    let shown: Vec<String> = asked.iter().map(|(path, post)| format!("{}{path}", if *post { "+" } else { "" })).collect();
    let expected = [
        "/",
        "/api/audio",
        "+/api/background",
        "+/api/cancel",
        "+/api/dj/action",
        "/api/dj/sessions",
        "/api/dj/sessions/",
        "/api/dj/state",
        "/api/dj/verify-pin",
        "/api/library",
        "/api/preview",
        "+/api/rate",
        "/api/rating",
        "+/api/request",
        "/api/state",
        "/api/texts",
        "/api/verify-pin",
        "/dj",
        "/phone.js",
        "/songbook-search.js",
    ];
    assert_eq!(expected, shown[..]);
}

#[tokio::test]
async fn guests_phones_get_every_field_they_read() {
    let party = busy_party().await;
    let state = party.json(&format!("/api/state?client={CLIENT}")).await;

    let read = part(pages::GUESTS, "async function refreshState", "async function send");
    assert_eq!(Vec::<String>::new(), missing(all(r"\bs\.(\w+)", read), &state));
    let background = part(pages::SCRIPT, "function showBackground", "async function");
    assert_eq!(Vec::<String>::new(), missing(all(r"\bs\.(\w+)", background), &state));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bm\.(\w+)", pages::GUESTS), &state["mine"][0]));
    assert_eq!("requested", state["taken"]["abba"]);
}

#[tokio::test]
async fn the_djs_phone_gets_every_field_it_reads() {
    let party = busy_party().await;
    let state = party.json("/api/dj/state").await;

    assert_eq!(Vec::<String>::new(), missing(all(r"\bstate\.(\w+)", pages::DJ), &state));
    let background = part(pages::SCRIPT, "function showBackground", "async function");
    assert_eq!(Vec::<String>::new(), missing(all(r"\bs\.(\w+)", background), &state));
    // The sessions have their own "s" and "p".
    let sessions = part(pages::DJ, "function renderSession()", "function songRow(");
    let page = pages::DJ.replace(sessions, "");
    assert_eq!(Vec::<String>::new(), missing(all(r"\bp\.(\w+)", &page), &state["players"][0]));
    let songs = all(r"\b(?:s|song|next)\.([a-z]\w*)", &page);
    let songs = songs.into_iter().filter(|field| !["name", "startedAt", "playerId"].contains(&field.as_str()));
    let songs: BTreeSet<String> = songs.collect();
    assert_eq!(Vec::<String>::new(), missing(songs.clone(), &state["queue"][0]));
    assert_eq!(Vec::<String>::new(), missing(songs, &state["requests"][0]));
    // Values the page compares with.
    assert!(pages::DJ.contains(&format!("{}:", state["playback"].as_str().unwrap())), "{}", state["playback"]);
    assert!(pages::DJ.contains(&format!("'{}'", state["players"][0]["difficulty"].as_str().unwrap())));
    assert!(state["lyricsHiding"].as_u64().unwrap() <= 5 && pages::DJ.contains(r#"min="0" max="5" step="1""#));
}

#[tokio::test]
async fn the_djs_phone_gets_every_field_of_a_session() {
    let party = busy_party().await;
    let page = part(pages::DJ, "function renderSession()", "function songRow(");
    let session = party.json("/api/dj/sessions").await["sessions"][0].clone();
    assert_eq!(Vec::<String>::new(), missing(all(r"\bs\.([a-z]\w*)", page), &session));

    let summary = party.json("/api/dj/sessions/3").await;
    let page = part(page, "async function showSummary", "function closeSummary");
    assert_eq!(Vec::<String>::new(), missing(all(r"\bd\.(\w+)", page), &summary));
    let (singers, songs) = page.split_once("session.summary_songs").unwrap();
    assert_eq!(Vec::<String>::new(), missing(all(r"\bp\.(\w+)", singers), &summary["singers"][0]));
    assert_eq!(Vec::<String>::new(), missing(all(r"\bp\.(\w+)", songs), &summary["songs"][0]));
    for score in [&summary["songs"][0]["singers"][0], &summary["best"]] {
        let read = ["share", "name", "playerId"].map(str::to_owned).into();
        assert_eq!(Vec::<String>::new(), missing(read, score));
    }
}

#[tokio::test]
async fn both_pages_get_every_field_of_the_song_to_rate() {
    let party = busy_party().await;
    for (page, path) in [(pages::GUESTS, "/api/state"), (pages::DJ, "/api/dj/state")] {
        let card = party.json(path).await["rating"].clone();
        let read = part(page, "function showRating(card)", "function closeRating()");
        assert_eq!(Vec::<String>::new(), missing(all(r"\bcard\.(\w+)", read), &card), "{path}");
    }
}

#[tokio::test]
async fn the_catalog_has_every_column_the_pages_read() {
    let party = Party::started().await;
    let catalog = party.unpacked("/api/library?v=1").await;

    let columns = all(r"\bs\[(\d+)\]", &format!("{}{}", pages::GUESTS, pages::DJ));
    let row = catalog["songs"][0].as_array().unwrap();
    for column in columns {
        assert!(column.parse::<usize>().unwrap() < row.len(), "column {column}");
    }
    assert_eq!(Vec::<String>::new(), missing(all(r"\blib\.(\w+)", pages::GUESTS), &catalog));
    assert!(catalog["v"].is_u64());
}

#[tokio::test]
async fn every_command_of_the_dj_page_is_understood() {
    let party = busy_party().await;
    let mut commands: Vec<(String, String)> = Regex::new(r"sendAction\(\\?'([a-z-]+)\\?'(?:,\s*\{([^}]*)\})?")
        .unwrap()
        .captures_iter(pages::DJ)
        .map(|c| (c[1].to_owned(), c.get(2).map_or("", |m| m.as_str()).to_owned()))
        .collect();
    // These two pass the action on in a variable.
    let queued = Regex::new(r"sendAction\(action \|\| '([a-z-]+)',\s*\{([^}]*)\}").unwrap();
    let queued = queued.captures(pages::DJ).unwrap();
    assert!(pages::DJ.contains("loadQueued(next, 'load-next')"));
    commands.extend([&queued[1], "load-next"].map(|action| (action.to_owned(), queued[2].to_owned())));

    let key = Regex::new(r"(\w+):").unwrap();
    for (action, fields) in &commands {
        let mut body = Map::from_iter([("action".to_owned(), json!(action))]);
        for field in key.captures_iter(fields) {
            let value = match &field[1] {
                "songId" | "requestId" => json!("abba"),
                "playerId" => json!(1),
                "playerIds" | "voice1PlayerIds" => json!([1]),
                "voice2PlayerIds" => json!([2]),
                "value" if action == "lyrics-hiding" => json!(3),
                "value" => json!(0.5),
                "difficulty" => json!("Easy"),
                "name" => json!("Anna"),
                "muted" | "open" | "enabled" | "confirmBlacklisted" => json!(true),
                other => panic!("{action} sends {other}, which is new"),
            };
            body.insert(field[1].to_owned(), value);
        }
        assert_eq!(StatusCode::OK, party.sent("/api/dj/action", body.clone().into()).await, "{body:?}");
    }

    let names: BTreeSet<&str> = commands.iter().map(|(action, _)| action.as_str()).collect();
    assert_eq!(36, names.len(), "{names:?}");
    // All but the switch for requests, which the songbook keeps itself.
    assert_eq!(commands.len() - 1, party.app.commands().len());
}

#[tokio::test]
async fn every_difficulty_of_the_dj_page_is_known() {
    let party = Party::on_the_djs_phone().await;
    let list = all(r"\[([^\]]*)\]\.map\(function \(d\)", pages::DJ).pop_first().unwrap();
    let names = all(r"'(\w+)'", &list);
    assert_eq!(3, names.len());
    for difficulty in names {
        let status =
            party.sent("/api/dj/action", json!({ "action": "difficulty", "playerId": 1, "difficulty": difficulty })).await;
        assert_eq!(StatusCode::OK, status, "{difficulty}");
    }
}

#[tokio::test]
async fn every_text_of_the_pages_is_there() {
    let party = Party::started().await;
    let answer = party.json("/api/texts?lang=pl").await;
    let texts = answer["texts"].as_object().unwrap();

    let mut keys = BTreeSet::new();
    for page in [pages::GUESTS, pages::DJ] {
        keys.extend(all(r#"data-t[pa]?="([^"]+)""#, page));
        keys.extend(all(r"\bt\('([\w.]+)'", page));
    }
    keys.extend(all(r"\bt\('([\w.]+)'", pages::SCRIPT));
    // Put together from a code.
    keys.remove("game_player.");
    keys.remove("difficulty.");
    keys.extend(["Easy", "Medium", "Hard"].map(|name| format!("difficulty.{name}")));
    keys.remove("dj.hide_lyrics_");
    keys.extend((0..=5).map(|step| format!("dj.hide_lyrics_{step}")));
    let statuses = part(pages::DJ, "var key = ({", "})[state.playback]");
    keys.extend(all(r":'(\w+)'", statuses).into_iter().map(|key| format!("game_player.{key}")));
    let status = ["waiting", "queue", "upnext", "onstage_now", "sung", "declined", "requested", "onstage"];
    keys.extend(status.map(|code| format!("status_{code}")));
    let refusal = ["onstage", "queued", "mine", "requested_by", "closed"];
    keys.extend(refusal.map(|code| format!("refusal_{code}")));

    let missing: Vec<&String> = keys.iter().filter(|key| !texts.contains_key(*key)).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// What it says when no PIN is set (D19).
#[tokio::test]
async fn the_dj_page_says_that_it_needs_a_pin_in_the_phones_language() {
    let party = Party::started().await;
    assert!(pages::DJ.contains(r#"data-t="dj.pin_required" hidden"#));
    let mut sentences = BTreeSet::new();
    for language in ["en", "pl"] {
        let answer = party.json(&format!("/api/texts?lang={language}")).await;
        let sentence = answer["texts"]["dj.pin_required"].as_str().unwrap().to_owned();
        assert!(sentence.contains("PIN"), "{sentence}");
        sentences.insert(sentence);
    }
    assert_eq!(2, sentences.len(), "each in its own words");
}

/// Ultrastar DJ's public link is not carried over (D12).
#[test]
fn no_page_knows_a_way_over_the_internet() {
    for page in [pages::GUESTS, pages::DJ, pages::SCRIPT, pages::SEARCH] {
        let page = page.to_lowercase();
        assert!(!["cloudflare", "publiclink", "link_ended", "https://"].iter().any(|word| page.contains(word)));
    }
}
