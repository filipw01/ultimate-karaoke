//! Not from C#: this half of `SongbookService` has no tests there.

use uk_http::reqwest::StatusCode;
use uk_songbook::SongbookEvent;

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
    assert_eq!([SongbookEvent::Changed], party.events()[..]);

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
    assert_eq!(4, party.events().len());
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

#[cfg(unix)]
mod public_link {
    use std::time::Duration;

    use uk_songbook::PublicLink;
    use uk_store::SidecarLocator;

    use super::*;

    fn public(cloudflared: &str) -> Party {
        let party = Party::with(|document| document.public_link = true);
        party.program("cloudflared", cloudflared);
        party.songbook.set_link_retry_delay(Duration::from_millis(20));
        party
    }

    /// Process id and arguments of each start of the fake.
    fn calls(party: &Party) -> Vec<(String, String)> {
        let calls = std::fs::read_to_string(party.folder.path().join("calls")).unwrap_or_default();
        calls.lines().map(|line| line.split_once(' ').unwrap()).map(|(a, b)| (a.to_owned(), b.to_owned())).collect()
    }

    fn kill(signal: &str, pid: &str) -> bool {
        std::process::Command::new("kill").args([signal, pid]).output().unwrap().status.success()
    }

    async fn link_after(party: &Party, calls_made: usize) -> String {
        let url = || match party.songbook.status().link {
            PublicLink::Open { url } => Some(url),
            _ => None,
        };
        party.until("the link is open", || calls(party).len() == calls_made && url().is_some()).await;
        url().unwrap()
    }

    /// The owner's choice (D12): guests on the Wi-Fi find it at once, the internet does not.
    #[tokio::test]
    async fn a_new_install_starts_on_the_wifi_without_a_public_link() {
        let party = Party::new_install();
        party.program("cloudflared", "cloudflared-links.sh");

        party.songbook.auto_start().await;
        tokio::time::sleep(Duration::from_millis(300)).await;

        let status = party.songbook.status();
        assert_eq!((true, true), (status.is_running, status.auto_start), "{:?}", status.error);
        assert_eq!((false, PublicLink::Off, false), (status.is_public, status.link, status.pin_enabled));
        assert_eq!(0, calls(&party).len(), "no cloudflared");
        assert_eq!(StatusCode::OK, party.status_of("/api/state").await);
        assert!(party.songbook.guest_url().is_none_or(|url| url.starts_with("http://")));

        party.songbook.set_public(true).await;
        link_after(&party, 1).await;
        assert!(party.saved().public_link, "the DJ can still switch it on");
        party.songbook.stop().await;
    }

    #[tokio::test]
    async fn guests_come_through_the_link_and_the_dj_page_is_closed() {
        let party = public("cloudflared-links.sh").start().await;
        let url = link_after(&party, 1).await;
        let (pid, arguments) = calls(&party).remove(0);

        assert_eq!(format!("https://lamp-{pid}.trycloudflare.com"), url);
        assert_eq!(Some(url), party.songbook.guest_url());
        let port = party.songbook.status().port;
        assert_eq!(format!("tunnel --no-autoupdate --url http://127.0.0.1:{port}"), arguments);

        assert_eq!(StatusCode::OK, party.status_of("/api/state").await);
        assert_eq!(false, party.json("/api/state").await["djAvailable"]);
        for path in ["/dj", "/api/dj/verify-pin"] {
            assert_eq!(StatusCode::NOT_FOUND, party.status_of(path).await, "{path}");
        }
        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of("/api/dj/state").await);
        assert_eq!(StatusCode::UNAUTHORIZED, party.sent("/api/dj/action", serde_json::json!({ "action": "stop" })).await);
        assert!(party.app.commands().is_empty());
    }

    #[tokio::test]
    async fn the_pin_does_not_open_the_dj_page_to_the_internet() {
        let party = public("cloudflared-links.sh");
        party.songbook.set_pin_enabled(true);
        let party = party.start().await;

        assert_eq!(StatusCode::UNAUTHORIZED, party.status_of("/api/dj/state?pin=1234").await);
        assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/dj/verify-pin?pin=1234").await);
    }

    #[tokio::test]
    async fn the_wifi_is_closed_meanwhile() {
        let party = public("cloudflared-links.sh").start().await;
        for url in party.songbook.urls() {
            assert!(http_client().get(&url).send().await.is_err(), "{url}");
        }

        party.songbook.set_public(false).await;

        assert_eq!(PublicLink::Off, party.songbook.status().link);
        assert!(!party.saved().public_link);
        assert_eq!(StatusCode::OK, party.status_of("/dj").await);
    }

    #[tokio::test]
    async fn stopping_ends_cloudflared() {
        let party = public("cloudflared-links.sh").start().await;
        link_after(&party, 1).await;
        let pid = calls(&party).remove(0).0;
        assert!(kill("-0", &pid));

        party.songbook.stop().await;

        assert_eq!((PublicLink::Off, None), (party.songbook.status().link, party.songbook.guest_url()));
        party.until("cloudflared has ended", || !kill("-0", &pid)).await;
        assert_eq!(1, calls(&party).len());
    }

    #[tokio::test]
    async fn a_dropped_songbook_takes_cloudflared_with_it() {
        let party = public("cloudflared-links.sh").start().await;
        link_after(&party, 1).await;
        let pid = calls(&party).remove(0).0;
        let Party { songbook, folder: _folder, .. } = party;

        drop(songbook);

        for _ in 0..500 {
            if !kill("-0", &pid) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("cloudflared still runs");
    }

    #[tokio::test]
    async fn a_lost_link_is_opened_again_with_a_new_address() {
        let party = public("cloudflared-links.sh").start().await;
        let first = link_after(&party, 1).await;

        assert!(kill("-9", &calls(&party)[0].0));

        let second = link_after(&party, 2).await;
        assert_ne!(first, second);
        assert_eq!(Some(second), party.songbook.guest_url());
        assert!(!party.events().contains(&SongbookEvent::LinkLost));
    }

    #[tokio::test]
    async fn after_three_more_tries_the_dj_has_to_decide() {
        let party = public("cloudflared-ends.sh").start().await;
        party.until("it gave up", || party.events().contains(&SongbookEvent::LinkLost)).await;

        assert_eq!(4, calls(&party).len());
        let reason = "The public link was lost — stop and start the songbook, or switch to Wi-Fi.".to_owned();
        assert_eq!(PublicLink::Failed { reason }, party.songbook.status().link);
        assert_eq!(None, party.songbook.guest_url());
        assert!(party.songbook.status().is_running);
    }

    #[tokio::test(start_paused = true)]
    async fn without_a_link_in_time_the_reason_is_told() {
        let party = public("cloudflared-silent.sh").start().await;
        let asked = tokio::time::Instant::now();

        party.until("it gave up", || matches!(party.songbook.status().link, PublicLink::Failed { .. })).await;

        assert!((40..45).contains(&asked.elapsed().as_secs()), "{:?}", asked.elapsed());
        let PublicLink::Failed { reason } = party.songbook.status().link else { unreachable!() };
        assert!(reason.starts_with("Cloudflare did not hand out a link in time"));
        assert!(!party.events().contains(&SongbookEvent::LinkLost));
    }

    #[tokio::test]
    async fn without_cloudflared_the_reason_is_told() {
        if SidecarLocator::in_folders([]).cloudflared().is_some() {
            // It would open a real link.
            eprintln!("skipped: cloudflared is installed here");
            return;
        }

        let party = Party::with(|document| document.public_link = true).start().await;
        party.until("it gave up", || matches!(party.songbook.status().link, PublicLink::Failed { .. })).await;
        let PublicLink::Failed { reason } = party.songbook.status().link else { unreachable!() };
        assert!(reason.starts_with("cloudflared is missing"));
    }
}
