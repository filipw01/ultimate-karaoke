use serde_json::json;
use uk_core::playback::PlaybackState;
use uk_songbook::{GameCommand, OnStageSong};

use crate::app::{App, USDB, ids};

const GONE: &str = "This song is no longer available";

#[tokio::test]
async fn only_songs_guests_could_have_are_loaded_or_queued_from_the_library() {
    let app = App::started().await;
    app.host.party(|party| party.marks.broken = ids(&["abba"]));
    app.service.marks_changed();
    for song in ["abba", "unknown"] {
        assert_eq!(Err(GONE.to_owned()), app.control(json!({"action":"load","songId":song})).await);
    }
    app.control(json!({"action":"load","songId":"toto"})).await.unwrap();
    assert_eq!(1, app.host.ran().len());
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
    ] {
        assert!(app.control(action.clone()).await.unwrap_err().starts_with("A song is playing"), "{action}");
    }
    assert!(app.host.ran().is_empty());
}

#[tokio::test]
async fn the_next_song_comes_from_the_queue() {
    let app = App::started().await;
    assert!(app.control(json!({ "action": "load-next" })).await.unwrap_err().starts_with("Queue is empty"));

    app.host.enqueue(&["toto", "abba", "toto", USDB]);
    app.control(json!({ "action": "load-next" })).await.unwrap();
    assert_eq!([GameCommand::LoadQueued { song_id: "1".to_owned(), confirm_blacklisted: false }], app.host.ran()[..]);
    // Not the first "toto", which is another entry
    app.control(json!({ "action": "load-queue", "songId": "3" })).await.unwrap();
    assert_eq!(["abba", USDB], app.host.queue()[..]);
    assert_eq!(Err(GONE.to_owned()), app.control(json!({ "action": "load-queue", "songId": "3" })).await);

    app.host.go_online(false);
    assert_eq!(Err(GONE.to_owned()), app.control(json!({ "action": "load-queue", "songId": "4" })).await);
    app.control(json!({ "action": "remove-queue", "songId": "4" })).await.unwrap();
    assert_eq!(Err(GONE.to_owned()), app.control(json!({ "action": "remove-queue", "songId": "4" })).await);
}

#[tokio::test]
async fn a_blacklisted_song_in_the_queue_has_to_be_confirmed() {
    let app = App::started().await;
    app.host.enqueue(&["abba"]);
    app.host.party(|party| party.marks.blacklisted = ids(&["abba"]));
    app.service.marks_changed();
    for action in ["load-next", "load-queue"] {
        let refused = app.control(json!({ "action": action, "songId": "1" })).await.unwrap_err();
        assert!(refused.starts_with("Blacklisted"), "{refused}");
    }
    app.control(json!({ "action": "load-next", "confirmBlacklisted": true })).await.unwrap();
    assert!(app.host.queue().is_empty());
}

#[tokio::test]
async fn playback_follows_the_stage_and_keep_is_forwarded() {
    let app = App::started().await;
    assert!(app.control(json!({"action":"play"})).await.is_err());
    app.host.party(|party| party.controls.can_play = true);
    app.control(json!({"action":"play"})).await.unwrap();
    app.control(json!({"action":"keep","enabled":true})).await.unwrap();
    assert_eq!([GameCommand::Play, GameCommand::Keep(true)], app.host.ran()[..]);
}

#[tokio::test]
async fn a_phone_closes_the_result_only_while_it_is_open() {
    let app = App::started().await;
    assert_eq!(Err("The scores are closed already.".to_owned()), app.control(json!({"action":"close-result"})).await);
    app.host.party(|party| party.result_open = true);
    assert_eq!(json!(true), app.state().await["resultOpen"]);
    app.control(json!({"action":"close-result"})).await.unwrap();
    assert_eq!([GameCommand::CloseResult], app.host.ran()[..]);
}

#[tokio::test]
async fn sing_now_is_for_a_queued_song_between_songs() {
    let app = App::started().await;
    app.host.enqueue(&["toto", "abba"]);
    let now = |id: &str| json!({ "action": "sing-now", "songId": id });
    assert_eq!(Err(GONE.to_owned()), app.control(now("9")).await);
    app.host.party(|party| party.marks.blacklisted = ids(&["abba"]));
    assert!(app.control(now("2")).await.unwrap_err().starts_with("Blacklisted"));
    for playback in [PlaybackState::Countdown, PlaybackState::Playing, PlaybackState::Paused] {
        app.host.party(|party| party.playback = playback);
        let (status, answer) = app.post("/api/control", &now("1")).await;
        assert_eq!((409, &json!("in_song")), (status.as_u16(), &answer["code"]), "{playback:?}");
    }
    assert!(app.host.ran().is_empty());
    app.host.party(|party| party.playback = PlaybackState::Score);
    app.control(now("1")).await.unwrap();
    assert_eq!([GameCommand::SingNow { song_id: "1".to_owned(), confirm_blacklisted: false }], app.host.ran()[..]);

    // Loaded from the queue already: it only has to start
    app.host.party(|party| {
        party.playback = PlaybackState::Loaded;
        party.controls.can_play = true;
        party.controls.on_stage = Some(OnStageSong { song_id: "queen".into(), entry_id: "7".into() });
    });
    app.control(now("7")).await.unwrap();
    app.control(json!({ "action": "remove-queue", "songId": "7" })).await.unwrap();
    assert_eq!([GameCommand::Play, GameCommand::RemoveFromQueue { song_id: "7".to_owned() }], app.host.ran()[..]);
    app.host.party(|party| party.playback = PlaybackState::Playing);
    assert_eq!(Err(GONE.to_owned()), app.control(json!({ "action": "remove-queue", "songId": "7" })).await);
}

#[tokio::test]
async fn a_song_is_moved_only_among_queued_ones() {
    let app = App::started().await;
    app.host.enqueue(&["toto", "abba"]);
    let to = |id: &str, before: Option<&str>| json!({ "action": "move-to", "songId": id, "before": before });
    for body in [to("9", None), to("1", Some("9")), json!({ "action": "move-next", "songId": "9" })] {
        assert_eq!(Err(GONE.to_owned()), app.control(body).await);
    }
    assert!(app.host.ran().is_empty());
    app.control(to("2", Some("1"))).await.unwrap();
    app.control(json!({ "action": "move-next", "songId": "2" })).await.unwrap();
    assert_eq!(2, app.host.ran().len());
}
