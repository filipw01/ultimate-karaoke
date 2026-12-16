//! Not from C#: there the sentences are put together in `UsdbService`.

use uk_usdb::UsdbStatus;

#[test]
fn status_prints_as_ultrastar_djs_sentences() {
    let rows = [
        (UsdbStatus::Idle, ""),
        (UsdbStatus::NoInternet, "Offline — no internet connection"),
        (UsdbStatus::Offline { error: "timed out".into() }, "Offline — timed out"),
        (UsdbStatus::Connected { username: "dj".into() }, "Connected as dj"),
        (UsdbStatus::Downloading { songs: 0 }, "Downloading catalog…"),
        (UsdbStatus::Downloading { songs: 12_300 }, "Downloading catalog… 12,300 songs"),
        (UsdbStatus::Synced { songs: 27_000, updated: None }, "27,000 USDB songs"),
        (UsdbStatus::Synced { songs: 27_000, updated: Some(0) }, "27,000 USDB songs (0 updated)"),
        (UsdbStatus::Stopped { songs: 500, full: true }, "Sync stopped — 500 songs so far, resume with Sync"),
        (UsdbStatus::Stopped { songs: 500, full: false }, "Sync stopped — 500 songs so far"),
        (UsdbStatus::SyncFailed { error: "disk full".into() }, "Sync failed — disk full"),
    ];
    for (status, sentence) in rows {
        assert_eq!(sentence, status.to_string());
    }
}
