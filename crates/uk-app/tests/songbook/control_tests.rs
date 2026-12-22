use serde_json::json;
use uk_songbook::GameCommand;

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
