use chrono::{DateTime, Utc};
use uk_core::queue::{RestoredParty, SavedParty, SavedQueueEntry, SavedRequest};
use uk_core::songs::Song;

fn find(id: &str) -> Option<Song> {
    ["a", "b", "c"].contains(&id).then(|| Song { id: id.to_owned(), ..Song::default() })
}

fn at() -> DateTime<Utc> {
    "2026-11-22T21:00:00Z".parse().unwrap()
}

fn queued(song_id: &str, guest: Option<&str>) -> SavedQueueEntry {
    SavedQueueEntry { song_id: song_id.to_owned(), guest: guest.map(str::to_owned) }
}

fn request(song_id: &str, guest: &str) -> SavedRequest {
    SavedRequest { song_id: song_id.to_owned(), guest: guest.to_owned(), at: at() }
}

fn queue_of(party: &RestoredParty) -> Vec<(&str, Option<&str>)> {
    party.queue.iter().map(|(song, guest)| (song.id.as_str(), guest.as_deref())).collect()
}

fn requests_of(party: &RestoredParty) -> Vec<(&str, &str)> {
    party.requests.iter().map(|(song, r)| (song.id.as_str(), r.guest.as_str())).collect()
}

#[test]
fn queue_comes_back_in_order_with_the_guest_names() {
    let saved =
        SavedParty { queue: vec![queued("b", Some("Anna")), queued("a", None), queued("c", Some(" "))], requests: vec![] };

    assert_eq!(vec![("b", Some("Anna")), ("a", None), ("c", None)], queue_of(&saved.restore(find)));
}

#[test]
fn songs_gone_from_the_library_are_skipped() {
    let saved = SavedParty {
        queue: vec![queued("gone", Some("Anna")), queued("a", None)],
        requests: vec![request("gone2", "Ben"), request("b", "Ben")],
    };

    let party = saved.restore(find);

    assert_eq!(vec![("a", None)], queue_of(&party));
    assert_eq!(vec![("b", "Ben")], requests_of(&party));
}

#[test]
fn requests_already_queued_or_twice_are_left_out() {
    let saved = SavedParty {
        queue: vec![queued("a", None)],
        requests: vec![request("a", "Anna"), request("b", "Ben"), request("b", "Cleo")],
    };

    assert_eq!(vec![("b", "Ben")], requests_of(&saved.restore(find)));
}

#[test]
fn an_old_or_damaged_file_restores_nothing() {
    // The lists may be missing or null in the file.
    for json in ["{}", r#"{ "queue": null, "requests": null }"#] {
        let saved: SavedParty = serde_json::from_str(json).unwrap();
        assert_eq!(RestoredParty::default(), saved.restore(find), "{json}");
    }
}
