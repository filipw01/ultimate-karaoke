//! C#: the tests of `UsdbClient` in `UsdbTests.cs`, over real HTTP to a server on this computer.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::http::StatusCode;
use uk_core::songs::{UsdbClient, UsdbWatermark};
use uk_usdb::HttpUsdbClient;

use crate::fake_site::{FakeSite, Row, page};

const EXPIRED: &str = "<html>You are not logged in. Login to use this function.</html>";

fn client(site: &FakeSite) -> HttpUsdbClient {
    HttpUsdbClient::at(&site.url).unwrap()
}

async fn page_sizes(client: &HttpUsdbClient) -> Vec<usize> {
    let mut sizes = Vec::new();
    client
        .fetch_all_pages(|page| {
            sizes.push(page.len());
            Ok(())
        })
        .await
        .unwrap();
    sizes
}

#[tokio::test]
async fn fetch_all_pages_pages_until_short_page() {
    // 100 rows, then 100, then 5 → three requests.
    let site = FakeSite::answering(|request| {
        let start: i32 = request.form["start"].parse().unwrap();
        let count = if start >= 200 { 5 } else { 100 };
        page((start + 1..=start + count).map(|i| Row::with(i, i.into())))
    })
    .await;

    assert_eq!(vec![100, 100, 5], page_sizes(&client(&site)).await);

    let requests = site.requests();
    assert_eq!(3, requests.len());
    assert_eq!("/index.php?link=list", requests[0].path);
    let sent = ["order", "ud", "limit", "start", "details"].map(|field| requests[1].form[field].as_str());
    assert_eq!(["id", "asc", "100", "100", "1"], sent);
}

#[tokio::test]
async fn fetch_updated_stops_at_watermark() {
    // Newest first: mtimes 110..11; watermark 100 with id 100 known → 10 new rows (110..101).
    let site = FakeSite::answering(|_| page((0..100).map(|i| Row::with(110 - i, (110 - i).into())))).await;
    let mut progress = Vec::new();

    let watermark = UsdbWatermark { last_mtime: 100, ids: HashSet::from([100]) };
    let updated = client(&site).fetch_updated(&watermark, |p| progress.push(p.fetched)).await.unwrap();

    assert_eq!(10, updated.len());
    assert_eq!(110, updated[0].song_id);
    assert_eq!(vec![10], progress);
    let requests = site.requests();
    assert_eq!(1, requests.len());
    assert_eq!(("lastchange", "desc"), (requests[0].form["order"].as_str(), requests[0].form["ud"].as_str()));
}

#[tokio::test]
async fn login_rejected_text_means_false() {
    let site = FakeSite::answering(|_| "<html>Login or Password invalid</html>".into()).await;
    let client = client(&site);

    assert!(!client.login("u", "p").await.unwrap());
    assert!(!client.is_logged_in());
    let request = &site.requests()[0];
    assert_eq!("/", request.path);
    assert_eq!(["u", "p", "Login"], ["user", "pass", "login"].map(|field| request.form[field].as_str()));
}

#[tokio::test]
async fn get_song_txt_fails_when_no_textarea() {
    let site = FakeSite::answering(|_| "<html>nope</html>".into()).await;

    let error = client(&site).song_txt(7).await.unwrap_err();

    assert_eq!("USDB returned no song text for #7 (deleted, or not logged in)", error.message);
    // No source: USDB did answer.
    assert!(error.source.is_none());
}

// --- Not from C# ---

#[tokio::test]
async fn login_is_kept_with_the_cookie() {
    let site = FakeSite::answering(|request| {
        if request.path == "/" { "welcome".into() } else { "<textarea>#TITLE:Żółw\r\nE</textarea>".into() }
    })
    .await;
    let client = client(&site);

    assert!(client.login("dj & co", "pä=ss").await.unwrap());
    assert!(client.is_logged_in());
    assert_eq!("#TITLE:Żółw\nE", client.song_txt(7).await.unwrap());

    let requests = site.requests();
    assert_eq!(("dj & co", "pä=ss"), (requests[0].form["user"].as_str(), requests[0].form["pass"].as_str()));
    assert_eq!("/index.php?link=gettxt&id=7", requests[1].path);
    assert_eq!("1", requests[1].form["wd"]);
    assert_eq!((None, Some("PHPSESSID=abc".into())), (requests[0].cookie.clone(), requests[1].cookie.clone()));
    client.logout();
    assert!(!client.is_logged_in());
}

#[tokio::test]
async fn expired_session_logs_in_again_and_goes_on() {
    // The second page finds the session expired. Read as an empty page, it would end the list.
    let pages = AtomicUsize::new(0);
    let site = FakeSite::answering(move |request| {
        if request.path == "/" {
            return "welcome".into();
        }

        if pages.fetch_add(1, Ordering::SeqCst) == 1 {
            return EXPIRED.into();
        }

        let start: i32 = request.form["start"].parse().unwrap();
        page((start..start + if start == 0 { 100 } else { 3 }).map(|i| Row::with(i, 1)))
    })
    .await;
    let client = client(&site);
    client.login("u", "p").await.unwrap();

    assert_eq!(vec![100, 3], page_sizes(&client).await);

    let paths: Vec<String> = site.requests().into_iter().map(|request| request.path).collect();
    let list = "/index.php?link=list";
    assert_eq!(vec!["/", list, list, "/", list], paths);
}

#[tokio::test]
async fn expired_session_without_a_way_back_is_an_error() {
    // Never logged in.
    let site = FakeSite::answering(|_| EXPIRED.into()).await;
    let error = client(&site).fetch_all_pages(|_| Ok(())).await.unwrap_err();
    assert_eq!("Not connected to USDB — connect under Song Sources", error.message);
    assert_eq!(1, site.requests().len());

    // The password was changed meanwhile.
    let logins = AtomicUsize::new(0);
    let site = FakeSite::answering(move |request| match request.path.as_str() {
        "/" if logins.fetch_add(1, Ordering::SeqCst) == 0 => "welcome".into(),
        "/" => "Login or Password invalid".into(),
        _ => EXPIRED.into(),
    })
    .await;
    let client = client(&site);
    client.login("u", "p").await.unwrap();
    let error = client.song_txt(7).await.unwrap_err();
    assert_eq!("USDB login rejected — check the credentials under Song Sources", error.message);
    assert!(!client.is_logged_in());
}

#[tokio::test]
async fn failed_requests_have_a_source() {
    let site = FakeSite::with_status(|_| (StatusCode::BAD_GATEWAY, "<textarea>not a song</textarea>".into())).await;
    let error = client(&site).song_txt(7).await.unwrap_err();
    assert!(error.source.is_some() && error.message.contains("502"), "{error}");

    let nobody = HttpUsdbClient::at("http://127.0.0.1:1").unwrap();
    let error = nobody.login("u", "p").await.unwrap_err();
    assert!(error.source.is_some() && error.message.starts_with("USDB request failed: "), "{error}");
    assert!(!nobody.is_logged_in());
}

#[tokio::test]
async fn error_of_the_receiver_ends_the_list() {
    let site = FakeSite::answering(|_| page((0..100).map(|i| Row::with(i, 1)))).await;
    let full = || uk_core::songs::UsdbError { message: "disk full".into(), source: None };

    let error = client(&site).fetch_all_pages(|_| Err(full())).await.unwrap_err();

    assert_eq!("disk full", error.message);
    assert_eq!(1, site.requests().len());
}
