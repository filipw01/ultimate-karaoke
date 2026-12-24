use chrono::Utc;
use serde_json::json;
use uk_app::songbook::{Background, Marks, SongbookNews};
use uk_app::{Notice, Said};
use uk_core::history::{Performance, SingerResult};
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
async fn the_host_hears_of_a_request() {
    let app = App::started().await;
    assert_eq!(StatusCode::OK, app.ask_for("abba", "Anna").await.0);

    let title = Said::format("songbook.wants_to_sing", "{0} wants to sing", &["Anna".into()]);
    assert_eq!("Anna wants to sing", title);
    let message = Notice::info(title, "ABBA – Waterloo");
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

    app.accept("1");
    assert_eq!(waterloo("queue|2"), mine().await);
    app.control(json!({ "action": "load-next" })).await.unwrap();
    assert_eq!(waterloo("upnext"), mine().await);
    app.control(json!({ "action": "load-next" })).await.unwrap();
    assert_eq!(waterloo("onstage_now"), mine().await);
    app.control(json!({ "action": "load", "songId": "queen" })).await.unwrap();
    assert_eq!(waterloo("sung"), mine().await);
}

#[tokio::test]
async fn a_guest_may_change_their_mind_until_the_host_decides() {
    let app = App::started().await;
    app.ask_for("abba", "Anna").await;
    assert_eq!(StatusCode::OK, app.cancel("1").await);
    assert_eq!(StatusCode::CONFLICT, app.cancel("1").await);
    assert!(app.state().await["mine"].as_array().unwrap().is_empty());

    app.ask_for("abba", "Anna").await;
    app.accept("2");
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
    assert_eq!(json!({ "count": 1, "liked": 5.0 }), app.json("/api/rating?id=abba").await);
    assert_eq!(json!({ "count": 0, "liked": null }), app.json("/api/rating?id=toto").await);
    assert_eq!(1, app.host.party(|party| party.rated), "the library shows it");
}

/// Anna sang it to the end.
fn sung(app: &App, id: &str) {
    let song = app.host.song(id);
    let anna = SingerResult {
        player_id: 1,
        name: Some("Anna".to_owned()),
        voice: 0,
        score: 5000,
        max_score: 10_000,
        possible_score: 10_000,
        difficulty: None,
        sang: Some(true),
        mic_name: None,
    };
    let failed = app.host.history.record_tonight(Performance {
        id: 0,
        song_id: song.id,
        artist: song.artist,
        title: song.title,
        started_at_utc: Utc::now(),
        sung_sec: 100.0,
        length_sec: 120.0,
        finished: true,
        difficulty: None,
        speed: 1.0,
        session_id: None,
        singers: vec![anna],
    });
    assert_eq!(None, failed);
}

#[tokio::test]
async fn guests_see_how_often_a_song_was_sung_and_how_it_was_rated() {
    let app = App::started().await;
    let version = async || app.state().await["numbersVersion"].clone();
    let before = version().await;
    assert_eq!(json!({}), app.json("/api/numbers").await["songs"]);
    assert_eq!(before, version().await, "nothing happened");

    sung(&app, "abba");
    sung(&app, "abba");
    let after_singing = version().await;
    assert_ne!(before, after_singing);
    app.host.ratings.song_sung(&app.host.song("toto"), true);
    for (client, liked) in [("0123456789abcdef", 5), ("fedcba9876543210", 2)] {
        let rating = json!({ "songId": "toto", "client": client, "liked": liked, "accuracy": 4 });
        assert_eq!(StatusCode::OK, app.post("/api/rate", &rating).await.0);
    }

    assert_ne!(after_singing, version().await);
    let numbers = app.json("/api/numbers").await;
    assert_eq!(json!({ "abba": [2, 0, null, null, 0], "toto": [0, 2, 3.5, 4.0, 0] }), numbers["songs"]);

    // A favourite is news too, and the songs are not sent again for it
    let state = app.state().await;
    app.host.party(|party| party.favourites = ids(&["queen", "toto"]));
    let marked = app.state().await;
    assert_ne!(state["numbersVersion"], marked["numbersVersion"]);
    assert_eq!(state["libraryVersion"], marked["libraryVersion"]);
    let songs = app.json("/api/numbers").await["songs"].clone();
    assert_eq!((json!([0, 0, null, null, 1]), json!([0, 2, 3.5, 4.0, 1])), (songs["queen"].clone(), songs["toto"].clone()));
}

#[tokio::test]
async fn guests_read_the_words_before_they_choose() {
    let app = App::started().await;
    assert_eq!(json!([["la", 0]]), app.json("/api/words?id=abba").await["lines"]);
    std::fs::remove_file(app.song_file("abba.txt")).unwrap();
    assert_eq!(StatusCode::NOT_FOUND, app.status_of("/api/words?id=abba").await, "its chart cannot be read");

    app.host.party(|party| party.marks.broken = ids(&["queen"]));
    app.service.marks_changed();
    assert_eq!(StatusCode::NOT_FOUND, app.status_of("/api/words?id=queen").await, "guests do not get this song");
}

#[tokio::test]
async fn a_guest_ends_the_evening_and_sees_its_summary() {
    let app = App::started().await;
    let end = async || app.post("/api/evening", &json!({ "action": "end" })).await;
    let can_end = async || app.json("/api/state").await["canEnd"].clone();
    assert_eq!(json!(false), can_end().await);
    app.host.party(|party| party.left_over = true);
    assert_eq!(json!(true), can_end().await, "names or a queue, and nobody sang");
    assert_eq!((StatusCode::OK, json!(null)), end().await, "nothing to sum up");
    assert_eq!(json!(false), can_end().await);

    sung(&app, "abba");
    assert_eq!(json!(true), can_end().await);
    app.host.party(|party| party.playback = PlaybackState::Playing);
    assert_eq!((StatusCode::CONFLICT, json!({ "code": "in_song" })), end().await);
    app.host.party(|party| party.playback = PlaybackState::Score);
    app.host.ratings.song_sung(&app.host.song("abba"), true);
    assert_eq!(json!("abba"), app.json("/api/state").await["rating"]["songId"]);

    let (status, summary) = end().await;
    assert_eq!(StatusCode::OK, status);
    assert_eq!(json!(null), app.json("/api/state").await["rating"], "the next evening is not asked about it");
    assert_eq!((&json!("Waterloo"), &json!("Anna")), (&summary["songs"][0]["title"], &summary["singers"][0]["name"]));
    assert_eq!(json!("Waterloo"), summary["bestTitle"]);
    assert_eq!(json!(null), app.json("/api/tonight").await["session"]);
}

#[tokio::test]
async fn the_time_since_the_last_song_counts_from_its_end_and_not_during_one() {
    let app = App::started().await;
    assert_eq!(json!(null), app.state().await["idleSec"], "nothing was sung");
    app.host.party(|party| party.song_ended_at = Some(chrono::Utc::now() - chrono::TimeDelta::minutes(20)));
    let idle = app.state().await["idleSec"].as_u64().unwrap();
    assert!((1200..1210).contains(&idle), "{idle}");
    for playback in [PlaybackState::Countdown, PlaybackState::Playing, PlaybackState::Paused] {
        app.host.party(|party| party.playback = playback);
        assert_eq!(json!(null), app.state().await["idleSec"], "{playback:?}");
    }
}
