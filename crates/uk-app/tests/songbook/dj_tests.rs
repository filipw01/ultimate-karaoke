use serde_json::{Value, json};
use uk_core::playback::PlaybackState;
use uk_songbook::{DjCommand, DjTime};

use crate::app::{App, USDB, ids};

const GONE: &str = "This song is no longer available";

async fn rows(app: &App, list: &str) -> Vec<Value> {
    app.json("/api/dj/state").await[list].as_array().unwrap().clone()
}

#[tokio::test]
async fn the_phone_shows_the_queue_and_the_requests() {
    let app = App::started().await;
    app.ask_for("abba", "Anna").await;
    app.dj(json!({ "action": "accept-request", "requestId": "1" })).await.unwrap();
    app.host.enqueue(&[USDB]);
    app.ask_for("toto", "Ben").await;
    app.host.party(|party| party.marks.blacklisted = ids(&["abba"]));
    app.host.go_online(false);

    let queue = rows(&app, "queue").await;
    assert_eq!(2, queue.len());
    assert_eq!(("1", "Waterloo", "Anna"), text3(&queue[0], ["id", "title", "guest"]));
    assert_eq!((true, true, true), flags(&queue[0]));
    assert_eq!("abba", queue[0]["songId"], "to hear it on the phone");
    assert!(queue[1]["guest"].is_null());
    assert_eq!((false, false, false), flags(&queue[1]), "USDB is offline");
    let requests = rows(&app, "requests").await;
    assert_eq!(1, requests.len());
    assert_eq!(("2", "toto", "Ben"), text3(&requests[0], ["id", "songId", "guest"]));
}

fn text3<'a>(row: &'a Value, keys: [&str; 3]) -> (&'a str, &'a str, &'a str) {
    let [a, b, c] = keys.map(|key| row[key].as_str().unwrap_or_default());
    (a, b, c)
}

/// Available, blacklisted, next.
fn flags(row: &Value) -> (bool, bool, bool) {
    let flag = |key: &str| row[key].as_bool().unwrap();
    (flag("available"), flag("blacklisted"), flag("isNext"))
}

#[tokio::test]
async fn only_songs_guests_could_have_are_loaded_or_queued_from_the_library() {
    let app = App::started().await;
    app.host.party(|party| party.marks.broken = ids(&["abba"]));
    app.service.marks_changed();
    for action in ["load", "queue"] {
        for song in ["abba", "unknown"] {
            assert_eq!(Err(GONE.to_owned()), app.dj(json!({ "action": action, "songId": song })).await);
        }
        app.dj(json!({ "action": action, "songId": "toto" })).await.unwrap();
    }
    assert_eq!(2, app.host.ran().len());
    assert_eq!(["toto"], app.host.queue()[..]);
}

#[tokio::test]
async fn nothing_pushes_a_singer_off_the_stage() {
    let app = App::started().await;
    app.ask_for("abba", "Anna").await;
    app.host.enqueue(&["toto"]);
    app.host.party(|party| party.controls.can_load = false);
    for action in [
        json!({ "action": "load", "songId": "queen" }),
        json!({ "action": "load-next" }),
        json!({ "action": "load-queue", "songId": "1" }),
        json!({ "action": "load-request", "requestId": "1" }),
    ] {
        assert!(app.dj(action.clone()).await.unwrap_err().starts_with("A song is playing"), "{action}");
    }
    assert!(app.host.ran().is_empty());
    assert_eq!(1, rows(&app, "requests").await.len(), "it still waits");
}

#[tokio::test]
async fn the_next_song_comes_from_the_queue() {
    let app = App::started().await;
    assert!(app.dj(json!({ "action": "load-next" })).await.unwrap_err().starts_with("Queue is empty"));

    app.host.enqueue(&["toto", "abba", "toto", USDB]);
    app.dj(json!({ "action": "load-next" })).await.unwrap();
    assert_eq!([DjCommand::LoadQueued { song_id: "1".to_owned(), confirm_blacklisted: false }], app.host.ran()[..]);
    // Not the first "toto", which is another entry
    app.dj(json!({ "action": "load-queue", "songId": "3" })).await.unwrap();
    assert_eq!(["abba", USDB], app.host.queue()[..]);
    assert_eq!(Err(GONE.to_owned()), app.dj(json!({ "action": "load-queue", "songId": "3" })).await);

    app.host.go_online(false);
    assert_eq!(Err(GONE.to_owned()), app.dj(json!({ "action": "load-queue", "songId": "4" })).await);
    app.dj(json!({ "action": "remove-queue", "songId": "4" })).await.unwrap();
    assert_eq!(Err(GONE.to_owned()), app.dj(json!({ "action": "remove-queue", "songId": "4" })).await);
}

#[tokio::test]
async fn a_blacklisted_song_in_the_queue_has_to_be_confirmed() {
    let app = App::started().await;
    app.host.enqueue(&["abba"]);
    app.host.party(|party| party.marks.blacklisted = ids(&["abba"]));
    app.service.marks_changed();
    for action in ["load-next", "load-queue"] {
        let refused = app.dj(json!({ "action": action, "songId": "1" })).await.unwrap_err();
        assert!(refused.starts_with("Blacklisted"), "{refused}");
    }
    app.dj(json!({ "action": "load-next", "confirmBlacklisted": true })).await.unwrap();
    assert!(app.host.queue().is_empty());
}

#[tokio::test]
async fn the_dj_decides_about_requests() {
    let app = App::started().await;
    for song in ["abba", "toto", USDB] {
        app.ask_for(song, "Anna").await;
    }
    app.dj(json!({ "action": "load-request", "requestId": "1" })).await.unwrap();
    assert_eq!(Some("abba".to_owned()), app.host.party(|party| party.on_stage.as_ref().map(|song| song.id.clone())));
    app.dj(json!({ "action": "dismiss-request", "requestId": "2" })).await.unwrap();
    assert_eq!("declined", app.state().await["mine"][1]["status"]);
    let too_late = app.dj(json!({ "action": "dismiss-request", "requestId": "2" })).await.unwrap_err();
    assert!(too_late.starts_with("Too late"), "{too_late}");

    app.host.go_online(false);
    for action in ["accept-request", "load-request"] {
        for request in ["1", "3"] {
            assert_eq!(Err(GONE.to_owned()), app.dj(json!({ "action": action, "requestId": request })).await);
        }
    }
    assert_eq!([DjCommand::LoadRequest { request_id: "1".to_owned() }], app.host.ran()[..]);
}

#[tokio::test]
async fn a_button_works_when_the_game_player_allows_it() {
    let app = App::started().await;
    let buttons = ["play", "pause", "resume", "stop", "cancel-load", "home", "preview"];
    for action in buttons {
        assert!(app.dj(json!({ "action": action })).await.is_err(), "{action}");
    }
    assert!(app.host.ran().is_empty());

    app.host.party(|party| {
        let now = &mut party.controls;
        (now.can_play, now.can_pause, now.can_resume, now.can_stop) = (true, true, true, true);
        (now.can_cancel_load, now.can_home, now.can_preview) = (true, true, true);
    });
    for action in buttons {
        app.dj(json!({ "action": action })).await.unwrap();
    }
    use DjCommand::{CancelLoad, Home, Pause, Play, Preview, Resume, Stop};
    assert_eq!([Play, Pause, Resume, Stop, CancelLoad, Home, Preview], app.host.ran()[..]);
}

#[tokio::test]
async fn the_phone_shows_why_the_app_refused() {
    let app = App::started().await;
    app.host.party(|party| party.refuses = Some("Song has no notes.".to_owned()));
    assert_eq!(Err("Song has no notes.".to_owned()), app.dj(json!({ "action": "load", "songId": "abba" })).await);
}

#[tokio::test]
async fn knobs_that_do_nothing_now_say_so() {
    let app = App::started().await;
    let vocals = json!({ "action": "vocals-gain", "value": 0.5 });
    let instrumental = json!({ "action": "instrumental-gain", "value": 0.5 });
    let speed = json!({ "action": "speed", "value": 1.5 });
    assert!(app.dj(vocals.clone()).await.is_err() && app.dj(instrumental.clone()).await.is_err(), "no separate tracks");
    app.dj(speed.clone()).await.unwrap();
    app.host.party(|party| (party.controls.has_track_mix, party.controls.is_speed_round) = (true, true));
    app.dj(vocals).await.unwrap();
    app.dj(instrumental).await.unwrap();
    assert_eq!(Err("Speed Round controls the speed.".to_owned()), app.dj(speed).await);

    app.dj(json!({ "action": "mic-mix", "playerId": 2, "value": 0.5 })).await.unwrap();
    app.dj(json!({ "action": "mic-mute", "playerId": 2, "muted": true })).await.unwrap();
    assert!(app.dj(json!({ "action": "mic-mix", "playerId": 3, "value": 0.5 })).await.is_err());
    assert!(app.dj(json!({ "action": "mic-mute", "playerId": 3, "muted": true })).await.is_err());
}

#[tokio::test]
async fn skipping_ahead_needs_a_song_and_to_the_lyrics_something_to_skip() {
    let app = App::started().await;
    let skips =
        [json!({ "action": "skip-forward" }), json!({ "action": "seek", "value": 60 }), json!({ "action": "skip-lyrics" })];
    for skip in &skips {
        assert_eq!(Err("Nothing to skip right now".to_owned()), app.dj(skip.clone()).await);
    }

    let time = DjTime { position_sec: 5.0, start_sec: 0.0, end_sec: 200.0, playing: true, can_skip_to_lyrics: false };
    app.host.party(|party| party.controls.time = Some(time));
    app.dj(skips[0].clone()).await.unwrap();
    app.dj(skips[1].clone()).await.unwrap();
    assert!(app.dj(skips[2].clone()).await.is_err());
    app.host.party(|party| party.controls.time = Some(DjTime { can_skip_to_lyrics: true, ..time }));
    app.dj(skips[2].clone()).await.unwrap();
    assert_eq!([DjCommand::SkipForward, DjCommand::SkipTo(60.0), DjCommand::SkipToLyrics], app.host.ran()[..]);
}

#[tokio::test]
async fn a_singers_difficulty_is_fixed_while_they_sing() {
    let app = App::started().await;
    let set = |id: i32| json!({ "action": "difficulty", "playerId": id, "difficulty": "Hard" });
    app.dj(set(2)).await.unwrap();
    assert!(app.dj(set(3)).await.is_err(), "there is no player 3");

    app.host.party(|party| party.playback = PlaybackState::Countdown);
    let refused = app.dj(set(2)).await.unwrap_err();
    assert!(refused.starts_with("Locked while a song runs"), "{refused}");
}

#[tokio::test]
async fn whoever_sings_is_fixed_while_they_sing() {
    let app = App::started().await;
    let players = |ids: &[i32]| json!({ "action": "players", "playerIds": ids });
    let voices = |one: &[i32], two: &[i32]| json!({ "action": "duet-voices", "voice1PlayerIds": one, "voice2PlayerIds": two });
    app.dj(players(&[1, 2])).await.unwrap();
    assert!(app.dj(players(&[1, 3])).await.is_err(), "there is no player 3");
    assert!(app.dj(voices(&[1], &[])).await.is_err(), "not a duet");
    app.host.party(|party| party.controls.is_duet = true);
    app.dj(voices(&[1], &[])).await.unwrap();
    assert!(app.dj(voices(&[1], &[2])).await.is_err(), "player 2 is not chosen");

    app.host.party(|party| party.playback = PlaybackState::Paused);
    for action in [players(&[1]), voices(&[1], &[])] {
        let refused = app.dj(action).await.unwrap_err();
        assert!(refused.starts_with("The players changed"), "{refused}");
    }
}

#[tokio::test]
async fn the_phone_starts_and_ends_sessions_and_reads_their_summaries() {
    let app = App::started().await;
    let end = || app.dj(json!({ "action": "session-end" }));
    assert_eq!(Err("No singing session is running.".to_owned()), end().await);
    assert!(app.json("/api/dj/state").await["session"].is_null());

    app.host.history.start_session("Birthday").unwrap();
    let session = app.json("/api/dj/state").await["session"].clone();
    assert_eq!((&json!("Birthday"), &json!(0), &json!(null)), (&session["name"], &session["songs"], &session["endedAt"]));
    end().await.unwrap();
    app.dj(json!({ "action": "session-start", "name": "Another" })).await.unwrap();
    app.dj(json!({ "action": "singer-name", "playerId": 2, "name": "Ola" })).await.unwrap();
    let name = |name: &str| name.to_owned();
    let ran = [
        DjCommand::EndSession,
        DjCommand::StartSession { name: name("Another") },
        DjCommand::SetSingerName { player_id: 2, name: name("Ola") },
    ];
    assert_eq!(ran, app.host.ran()[..]);

    app.host.history.end_session().unwrap();
    app.host.history.start_session("").unwrap();
    let sessions = app.json("/api/dj/sessions").await["sessions"].clone();
    let names: Vec<&Value> = sessions.as_array().unwrap().iter().map(|session| &session["name"]).collect();
    assert_eq!([&json!(null), &json!("Birthday")], names[..], "the latest first");
    let summary = app.json(&format!("/api/dj/sessions/{}", session["id"])).await;
    assert_eq!(
        (&json!("Birthday"), &json!([]), &json!(null)),
        (&summary["session"]["name"], &summary["songs"], &summary["best"])
    );
}
