//! Not from C#: this half of `SongbookService` has no tests there.

use uk_http::reqwest::StatusCode;

use crate::party::{Party, http_client};

#[tokio::test]
async fn it_starts_and_stops_as_often_as_wanted() {
    let party = Party::new();
    assert_eq!((false, None), (party.songbook.status().is_running, party.songbook.guest_url()));
    for _ in 0..3 {
        party.songbook.start().await;
        party.songbook.start().await;
        assert_eq!(StatusCode::OK, party.status_of("/").await);
        party.songbook.stop().await;
        party.songbook.stop().await;
        assert!(!party.songbook.status().is_running);
    }
}

#[tokio::test]
async fn it_takes_the_same_port_again_after_phones_were_there() {
    let first = Party::started().await;
    let port = first.songbook.status().port;
    first.songbook.set_port(port);
    for _ in 0..2 {
        assert_eq!(StatusCode::OK, first.status_of("/api/state").await);
        let url = first.url("/");
        first.songbook.stop().await;
        assert!(http_client().get(&url).send().await.is_err(), "closed");
        first.songbook.start().await;
        assert_eq!((true, port), (first.songbook.status().is_running, first.songbook.status().port));
    }
}

#[tokio::test]
async fn a_taken_port_is_told() {
    let other = tokio::net::TcpListener::bind("0.0.0.0:0").await.unwrap();
    let port = other.local_addr().unwrap().port();
    let party = Party::with(|document| document.port = port);

    party.songbook.start().await;

    let status = party.songbook.status();
    assert!(!status.is_running);
    assert!(status.error.unwrap().starts_with(&format!("Cannot listen on port {port}: ")));
    assert_eq!(1, party.changes());

    drop(other);
    // A program that another test starts in this moment has the port too, until it has loaded.
    for _ in 0..100 {
        party.songbook.start().await;
        if party.songbook.status().is_running {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!((true, None), (party.songbook.status().is_running, party.songbook.status().error));
}

#[tokio::test]
async fn settings_are_kept_and_told() {
    let party = Party::new();
    party.songbook.set_auto_start(true);
    party.songbook.set_pin_enabled(true);
    party.songbook.set_requests_open(false);
    party.songbook.set_port(80);

    let saved = party.saved();
    assert_eq!((true, true, true, 1024), (saved.auto_start, saved.pin_enabled, saved.requests_closed, saved.port));
    assert_eq!(4, party.changes());
    party.songbook.regenerate_pin();
    assert_eq!(party.songbook.status().pin, party.saved().pin);
    assert_eq!(4, party.saved().pin.len());
}

#[tokio::test]
async fn it_starts_with_the_app_when_wanted() {
    let party = Party::new();
    party.songbook.auto_start().await;
    assert!(!party.songbook.status().is_running);

    let party = Party::with(|document| document.auto_start = true);
    party.songbook.auto_start().await;
    assert!(party.songbook.status().is_running);
}

#[tokio::test]
async fn a_changed_port_waits_for_the_next_start() {
    let party = Party::started().await;
    let port = party.songbook.status().port;
    party.songbook.set_port(if port == 5000 { 5001 } else { 5000 });

    assert_eq!(port, party.songbook.status().port, "the addresses shown are still the right ones");
    assert!(party.songbook.urls().iter().all(|url| url.ends_with(&format!(":{port}"))));
}

/// The owner's choice (D12).
#[tokio::test]
async fn a_new_install_starts_with_the_app_without_a_pin() {
    let party = Party::new_install();

    party.songbook.auto_start().await;

    let status = party.songbook.status();
    assert_eq!((true, true, false), (status.is_running, status.auto_start, status.pin_enabled), "{:?}", status.error);
    assert_eq!(StatusCode::OK, party.status_of("/api/state").await);
    assert_eq!(StatusCode::OK, party.status_of("/dj").await);
    assert!(party.songbook.guest_url().is_none_or(|url| url.starts_with("http://")), "on the Wi-Fi only");
}
