use serde_json::{Value, json};
use uk_core::localization::{Said, SaidArg};
use uk_core::players::{NextSinger, Who};
use uk_http::reqwest::StatusCode;
use uk_songbook::{GameCommand, GameSwitches};

use crate::party::{CLIENT, Party};

/// Ania joined from this phone; she sings Queen, the duet is for her and the voice in microphone 3, ABBA for anybody.
async fn evening() -> Party {
    let party = Party::started().await;
    let joined = json!({ "action": "join", "client": CLIENT, "name": "Ania" });
    assert_eq!(StatusCode::OK, party.sent("/api/singers", joined).await);
    for (song, singers) in
        [("queen", json!([{ "name": "Ania" }])), ("duet", json!([{ "name": "Ania", "voice": 0 }, { "mic": 3, "voice": 1 }]))]
    {
        let body = json!({ "action": "add", "songId": song, "singers": singers, "next": false, "client": CLIENT });
        assert_eq!(StatusCode::OK, party.sent("/api/queue", body).await);
    }
    party.app.party.lock().unwrap().queue.add(crate::fake_app::song("abba", "ABBA", "Waterloo"));
    party
}

async fn control(party: &Party, body: Value) -> (StatusCode, Value) {
    let answer = party.post("/api/control", &body).send().await.unwrap();
    let status = answer.status();
    (status, answer.json().await.unwrap_or(Value::Null))
}

fn ids(controls: &Value) -> Vec<&str> {
    controls["queue"].as_array().unwrap().iter().map(|song| song["id"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn every_phone_sees_the_queue_with_its_singers_and_what_plays() {
    let party = evening().await;

    let controls = party.json(&format!("/api/controls?client={CLIENT}")).await;

    assert_eq!(vec!["queen", "duet", "abba"], ids(&controls));
    assert_eq!(json!([{ "name": "Ania" }]), controls["singers"]["queen"]);
    assert_eq!(json!([{ "name": "Ania", "voice": 0 }, { "mic": 3, "voice": 1 }]), controls["singers"]["duet"]);
    assert_eq!(Value::Null, controls["singers"]["abba"], "whoever holds a microphone");
    assert_eq!(json!({ "notesHidden": false, "pointsHidden": false, "keep": false, "volume": 1.0 }), controls["switches"]);
    assert_eq!("countdown", controls["playback"]);
    assert_eq!(json!(3), controls["lyricsHiding"]);
    assert!(controls["libraryVersion"].is_u64());
}

#[tokio::test]
async fn anybody_moves_and_removes_queued_songs() {
    let party = evening().await;

    for (action, song) in [("move-down", "queen"), ("remove-queue", "abba"), ("move-up", "duet")] {
        let (status, answer) = control(&party, json!({ "action": action, "songId": song })).await;
        assert_eq!((StatusCode::OK, json!(true)), (status, answer["ok"].clone()), "{action}");
    }

    assert_eq!(vec!["duet", "queen"], ids(&party.json("/api/controls").await));
}

#[tokio::test]
async fn playback_controls_run_for_every_phone() {
    let party = evening().await;

    for body in [
        json!({ "action": "pause" }),
        json!({ "action": "speed", "value": 1.25 }),
        json!({ "action": "lyrics-hiding", "value": 5 }),
        json!({ "action": "speed-round", "enabled": true }),
        json!({ "action": "vocals-gain", "value": 0.35 }),
        json!({ "action": "load-next" }),
    ] {
        assert_eq!(StatusCode::OK, control(&party, body.clone()).await.0, "{body}");
    }

    let commands = party.app.party.lock().unwrap().commands.clone();
    assert_eq!(GameCommand::Pause, commands[0]);
    assert_eq!(GameCommand::SetSpeed(1.25), commands[1]);
    assert_eq!(6, commands.len());
}

#[tokio::test]
async fn switches_volume_and_navigation_go_to_the_game() {
    let party = evening().await;

    for body in [
        json!({ "action": "restart" }),
        json!({ "action": "skip-song" }),
        json!({ "action": "seek-to", "value": 3.5 }),
        json!({ "action": "hide-notes", "enabled": true }),
        json!({ "action": "hide-points", "enabled": true }),
        json!({ "action": "keep", "enabled": true }),
        json!({ "action": "volume", "value": 0.6 }),
    ] {
        assert_eq!(StatusCode::OK, control(&party, body.clone()).await.0, "{body}");
    }

    let games = party.app.party.lock().unwrap().commands.clone();
    assert_eq!(GameCommand::SeekTo(3.5), games[2]);
    assert_eq!(GameCommand::Restart, games[0]);
    let switches = party.json("/api/controls").await["switches"].clone();
    assert_eq!(json!({ "notesHidden": true, "pointsHidden": true, "keep": true, "volume": 0.6 }), switches);
}

#[tokio::test]
async fn a_refusal_comes_back_with_its_message() {
    let party = evening().await;
    party.app.party.lock().unwrap().refuses = Some("Not now".to_owned());

    assert_eq!(
        (StatusCode::CONFLICT, json!({ "ok": false, "code": "Not now", "message": "Not now" })),
        control(&party, json!({ "action": "pause" })).await
    );
}

#[tokio::test]
async fn why_a_song_does_not_load_is_said_in_the_phones_language() {
    let party = evening().await;
    // The TV speaks Polish
    let gone = Said::keyed("Ten film nie jest już dostępny na YouTube.".to_owned(), "error.unavailable", vec![]);
    let file = SaidArg::Text("a.mp3".to_owned());
    let missing = Said::keyed("Nie znaleziono pliku audio: a.mp3".to_owned(), "check.audio_missing", vec![file]);
    let raw = Said::from("mpv: no");
    party.app.party.lock().unwrap().cannot_load = Some(vec![gone, missing, raw]);

    let ask = async |body: Value, language: Option<&str>| {
        let mut request = party.post("/api/control", &body);
        if let Some(language) = language {
            request = request.header("Accept-Language", language);
        }
        let response = request.send().await.unwrap();
        assert_eq!(StatusCode::CONFLICT, response.status());
        let answer = response.json::<Value>().await.unwrap();
        assert_eq!("not_loaded", answer["code"]);
        answer["message"].as_str().unwrap().to_owned()
    };
    let polish = "Ten film nie jest już dostępny na YouTube.\nNie znaleziono pliku audio: a.mp3\nmpv: no";
    let english = "This video is no longer available on YouTube.\nAudio file not found: a.mp3\nmpv: no";
    for body in [json!({ "action": "sing-now", "songId": "abba" }), json!({ "action": "load", "songId": "abba" })] {
        assert_eq!(english, ask(body.clone(), Some("en")).await);
        assert_eq!(polish, ask(body.clone(), Some("pl-PL,pl;q=0.9")).await);
        assert_eq!(polish, ask(body, None).await, "as the TV says it");
    }
    assert_eq!(StatusCode::OK, control(&party, json!({ "action": "pause" })).await.0, "only loads are refused");
}

#[tokio::test]
async fn invalid_controls_and_the_old_request_switch_are_refused() {
    let party = evening().await;

    for body in [
        json!({ "action": "seek-to" }),
        json!({ "action": "hide-notes" }),
        json!({ "action": "keep", "value": 1 }),
        json!({ "action": "volume", "value": 1.5 }),
        json!({ "action": "requests", "open": false }),
        json!({ "action": "dance" }),
        json!({ "action": "speed", "value": 3 }),
    ] {
        assert_eq!(StatusCode::CONFLICT, control(&party, body.clone()).await.0, "{body}");
    }
    assert!(party.app.party.lock().unwrap().commands.is_empty());
}

#[tokio::test]
async fn the_controls_need_the_party_pin_when_it_is_on() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;

    assert_eq!(StatusCode::UNAUTHORIZED, party.status_of("/api/controls").await);
    assert_eq!(StatusCode::UNAUTHORIZED, party.sent("/api/control", json!({ "action": "pause" })).await);
    assert_eq!(StatusCode::OK, party.status_of("/api/controls?pin=1234").await);
    assert_eq!(StatusCode::OK, party.sent("/api/control?pin=1234", json!({ "action": "pause" })).await);
}

#[test]
fn a_singer_is_shown_by_name_or_by_microphone() {
    let named = NextSinger { who: Who::Name("Ania".to_owned()), voice: None };
    let voice = NextSinger { who: Who::Voice(2), voice: Some(1) };

    assert_eq!(json!({ "name": "Ania" }), serde_json::to_value(uk_songbook::PhoneNamed::from(&named)).unwrap());
    assert_eq!(json!({ "mic": 2, "voice": 1 }), serde_json::to_value(uk_songbook::PhoneNamed::from(&voice)).unwrap());
    assert_eq!(1.0, GameSwitches::default().volume, "everything at full");
}
