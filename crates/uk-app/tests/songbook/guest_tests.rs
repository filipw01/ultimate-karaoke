use serde_json::json;
use uk_app::Notice;
use uk_app::songbook::{Background, Marks, SongbookNews};
use uk_core::playback::PlaybackState;
use uk_http::reqwest::StatusCode;

use crate::app::{App, CLIENT, USDB, ids};

#[tokio::test]
async fn guests_get_only_what_can_be_played_now_and_plays_well() {
    let app = App::started().await;
    assert_eq!(["Waterloo", "Don't Stop Me Now", "Africa", "Last Christmas"], app.offered().await[..]);

    let version = app.state().await["libraryVersion"].clone();
    app.host.go_online(false);
    app.service.library_changed();
    assert_eq!(["Waterloo", "Don't Stop Me Now", "Africa"], app.offered().await[..]);
    assert_ne!(version, app.state().await["libraryVersion"], "phones fetch the songs again");

    let marks = Marks { broken: ids(&["abba"]), blacklisted: ids(&["queen"]), failed: ids(&["toto"]) };
    app.host.party(|party| party.marks = marks);
    app.service.marks_changed();
    assert!(app.offered().await.is_empty());
    for song in ["abba", "queen", "toto", USDB, "unknown"] {
        assert_eq!(StatusCode::NOT_FOUND, app.ask_for(song, "Anna").await.0, "{song}");
    }
    assert_eq!(4, app.state().await["songCount"], "all that are in the library");
}

#[tokio::test]
async fn marks_that_change_nothing_for_guests_do_not_bother_the_phones() {
    let app = App::started().await;
    let version = async || app.state().await["libraryVersion"].clone();
    let before = version().await;
    app.service.marks_changed();
    assert_eq!(before, version().await);

    app.host.party(|party| party.marks.broken = ids(&["abba"]));
    app.service.marks_changed();
    let marked = version().await;
    assert_ne!(before, marked);
    app.host.party(|party| party.marks.blacklisted = ids(&["abba"]));
    app.service.marks_changed();
    assert_eq!(marked, version().await, "out already");
}

#[tokio::test]
async fn the_dj_hears_of_a_request() {
    let app = App::started().await;
    assert_eq!(StatusCode::OK, app.ask_for("abba", "Anna").await.0);

    let message = Notice::info("Anna wants to sing", "ABBA – Waterloo");
    assert_eq!([SongbookNews::NewRequest(message)], app.messages()[..]);
    assert_eq!(1, app.host.party(|party| party.saved), "kept for a restart");

    let (status, answer) = app.ask_for("abba", "Anna").await;
    assert_eq!((StatusCode::CONFLICT, &json!("mine")), (status, &answer["message"]));
    assert!(app.messages().is_empty());
}

#[tokio::test]
async fn a_phone_follows_its_request() {
    let app = App::started().await;
    app.host.enqueue(&["toto"]);
    app.ask_for("abba", "Anna").await;
    let mine = async || {
        let mine = app.state().await["mine"].clone();
        (mine[0]["title"].as_str().unwrap().to_owned(), mine[0]["status"].as_str().unwrap().to_owned())
    };
    let waterloo = |status: &str| ("Waterloo".to_owned(), status.to_owned());
    assert_eq!(waterloo("waiting"), mine().await);

    app.dj(json!({ "action": "accept-request", "requestId": "1" })).await.unwrap();
    assert_eq!(waterloo("queue|2"), mine().await);
    app.dj(json!({ "action": "load-next" })).await.unwrap();
    assert_eq!(waterloo("upnext"), mine().await);
    app.dj(json!({ "action": "load-next" })).await.unwrap();
    assert_eq!(waterloo("onstage_now"), mine().await);
    app.dj(json!({ "action": "load", "songId": "queen" })).await.unwrap();
    assert_eq!(waterloo("sung"), mine().await);
}

#[tokio::test]
async fn a_guest_may_change_their_mind_until_the_dj_decides() {
    let app = App::started().await;
    app.ask_for("abba", "Anna").await;
    assert_eq!(StatusCode::OK, app.cancel("1").await);
    assert_eq!(StatusCode::CONFLICT, app.cancel("1").await);
    assert!(app.state().await["mine"].as_array().unwrap().is_empty());

    app.ask_for("abba", "Anna").await;
    app.dj(json!({ "action": "accept-request", "requestId": "2" })).await.unwrap();
    assert_eq!(StatusCode::CONFLICT, app.cancel("2").await);
}

#[tokio::test]
async fn guests_see_who_sings_and_the_next_five() {
    let app = App::started().await;
    app.host.enqueue(&["abba", "toto", "toto", USDB, "abba", "queen"]);
    let queen = app.host.song("queen");
    app.host.party(|party| (party.on_stage, party.playback) = (Some(queen), PlaybackState::Loaded));

    let state = app.state().await;
    assert!(state["nowPlaying"].is_null(), "nobody sings yet");
    let queue = state["queue"].as_array().unwrap();
    let shown: Vec<_> = queue.iter().map(|song| (song["id"].as_str().unwrap(), song["source"].as_str().unwrap())).collect();
    assert_eq!([("abba", "songs"), ("toto", "songs"), ("toto", "songs"), (USDB, "USDB"), ("abba", "songs")], shown[..]);
    assert_eq!("onstage", state["taken"]["queen"]);

    for (playback, is_sung) in [(PlaybackState::Countdown, true), (PlaybackState::Paused, true), (PlaybackState::Score, false)] {
        app.host.party(|party| party.playback = playback);
        assert_eq!(is_sung, app.state().await["nowPlaying"]["id"] == "queen", "{playback:?}");
    }
}

#[tokio::test]
async fn guests_switch_the_background_music() {
    let app = App::started().await;
    app.host.party(|party| party.background = Background { track: Some("Chill – Waves".to_owned()), enabled: true });
    assert_eq!(json!("Chill – Waves"), app.state().await["backgroundTrack"]);
    assert_eq!(StatusCode::NO_CONTENT, app.background("disable").await);
    assert_eq!(json!(false), app.state().await["backgroundEnabled"]);
}

#[tokio::test]
async fn guests_rate_the_song_just_sung() {
    let app = App::started().await;
    let rate = async |song: &str| app.post("/api/rate", &json!({ "songId": song, "client": CLIENT, "liked": 5 })).await.0;
    assert!(app.state().await["rating"].is_null());
    assert_eq!(StatusCode::CONFLICT, rate("abba").await);

    app.host.ratings.song_sung(&app.host.song("abba"), true);
    let card = app.state().await["rating"].clone();
    assert_eq!((&json!("abba"), &json!("Waterloo"), &json!(null)), (&card["songId"], &card["title"], &card["liked"]));
    assert_eq!(StatusCode::OK, rate("abba").await);
    assert_eq!(StatusCode::CONFLICT, rate("toto").await);

    assert_eq!(json!(5), app.state().await["rating"]["liked"]);
    assert_eq!(json!(5), app.json(&format!("/api/dj/state?client={CLIENT}")).await["rating"]["liked"]);
    assert_eq!(json!(null), app.json("/api/dj/state").await["rating"]["liked"], "nobody's stars");
    assert_eq!(json!({ "count": 1, "liked": 5.0 }), app.json("/api/rating?id=abba").await);
    assert_eq!(json!({ "count": 0, "liked": null }), app.json("/api/rating?id=toto").await);
    assert_eq!(1, app.host.party(|party| party.rated), "the library shows it");
}
