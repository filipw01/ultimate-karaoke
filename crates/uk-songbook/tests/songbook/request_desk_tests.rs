//! Not from C#: this half of `SongbookService` has no tests there. The rules for requests are tested in `uk-core`.

use serde_json::json;
use uk_core::queue::SavedParty;
use uk_core::songbook::{NewRequest, QueueView, Refusal};
use uk_songbook::{RequestDesk, Requester};

use crate::fake_app::{now, song};
use crate::party::CLIENT;

const EMPTY: QueueView = QueueView { queue: &[], active_index: None, loaded_song_id: None };

fn asks<'a>(song_id: &'a str, guest: &'a str) -> NewRequest<'a> {
    NewRequest { song_id, guest, client_id: CLIENT }
}

fn find(id: &str) -> Option<uk_core::songs::Song> {
    (id != "gone").then(|| song(id, &id.to_uppercase(), id))
}

fn saved() -> SavedParty {
    serde_json::from_value(json!({
        "queue": [{ "songId": "a", "guest": "Anna" }, { "songId": "gone", "guest": "Bob" }, { "songId": "b" }],
        "requests": [{ "songId": "c", "guest": "Cleo", "at": "2026-12-16T20:00:00Z" }],
    }))
    .unwrap()
}

#[test]
fn a_request_goes_from_waiting_to_sung() {
    let mut desk = RequestDesk::default();
    let queue = QueueView { queue: &["x", "a"], ..EMPTY };
    let on_stage = QueueView { loaded_song_id: Some("a"), ..EMPTY };
    let status = |desk: &RequestDesk, view| desk.mine(CLIENT, view, find)[0].status.clone();

    desk.request(asks("a", "Anna"), now(), EMPTY).unwrap();
    assert_eq!(("waiting".to_owned(), true), (status(&desk, EMPTY), desk.mine(CLIENT, EMPTY, find)[0].can_cancel));
    assert_eq!("requested", desk.taken(EMPTY)["a"]);

    let id = desk.waiting()[0].id.clone();
    assert_eq!(Some("a".to_owned()), desk.accept(&id));
    desk.observe(queue);
    assert_eq!("queue|2", status(&desk, queue));
    assert_eq!(("upnext", "queue|2"), (desk.taken(queue)["x"].as_str(), desk.taken(queue)["a"].as_str()));
    assert_eq!(Some(Requester { guest: "Anna", from_before: false }), desk.requester_of("a", queue));
    assert!(desk.waiting().is_empty());

    desk.observe(on_stage);
    assert_eq!("onstage_now", status(&desk, on_stage));
    assert_eq!("onstage", desk.taken(on_stage)["a"]);

    desk.observe(EMPTY);
    assert_eq!("sung", status(&desk, EMPTY));
    assert_eq!(None, desk.requester_of("a", EMPTY));
}

#[test]
fn my_requests_are_the_newest_first_with_their_songs() {
    let mut desk = RequestDesk::default();
    desk.request(asks("a", "Anna"), now(), EMPTY).unwrap();
    desk.request(asks("b", "Anna"), now(), EMPTY).unwrap();
    let first = desk.waiting()[0].id.clone();
    assert!(desk.dismiss(&first));
    assert!(!desk.dismiss(&first));

    let mine = desk.mine(CLIENT, EMPTY, find);

    let shown: Vec<_> = mine.iter().map(|m| (m.title.as_str(), m.artist.as_str(), m.status.as_str(), m.can_cancel)).collect();
    assert_eq!([("b", "B", "waiting", true), ("a", "A", "declined", false)], shown[..]);
    assert!(desk.mine("someone-else", EMPTY, find).is_empty());
    assert!(!desk.cancel(&mine[0].id, "someone-else"));
    assert!(desk.cancel(&mine[0].id, CLIENT));
}

#[test]
fn already_sung_songs_of_the_queue_can_be_asked_for_again() {
    let desk = RequestDesk::default();
    let taken = desk.taken(QueueView { queue: &["a", "b", "c", "d"], active_index: Some(1), loaded_song_id: None });

    assert_eq!((None, None), (taken.get("a"), taken.get("b")));
    assert_eq!(("upnext", "queue|2"), (taken["c"].as_str(), taken["d"].as_str()));
}

#[test]
fn a_party_goes_on_after_a_restart() {
    let (mut desk, queue) = RequestDesk::restore(&saved(), find);
    let ids: Vec<&str> = queue.iter().map(|s| s.id.as_str()).collect();
    let view = QueueView { queue: &ids, ..EMPTY };

    assert_eq!(["a", "b"], ids[..]);
    assert_eq!(Some(Requester { guest: "Anna", from_before: true }), desk.requester_of("a", view));
    assert_eq!(None, desk.requester_of("b", view));
    let waiting = desk.waiting();
    assert_eq!(("c", "Cleo", true), (waiting[0].song_id.as_str(), waiting[0].guest.as_str(), waiting[0].from_before));
    // No phone has it any more, but nobody else gets the song either.
    assert!(desk.mine(CLIENT, view, find).is_empty());
    assert_eq!(Err(Refusal::RequestedBy("Cleo".to_owned())), desk.request(asks("c", "Dora"), now(), view));
    assert_eq!("requested", desk.taken(view)["c"]);
    assert!(!desk.cancel(&waiting[0].id, CLIENT));
}

#[test]
fn what_is_saved_comes_back_the_same() {
    let (mut desk, _) = RequestDesk::restore(&saved(), find);
    let view = QueueView { queue: &["a", "b"], ..EMPTY };
    desk.request(asks("d", "Dora"), now(), view).unwrap();

    let (again, queue) = RequestDesk::restore(&desk.to_save(view), find);

    assert_eq!(desk.to_save(view), again.to_save(view));
    assert_eq!(2, queue.len());
    let guests: Vec<String> = again.waiting().into_iter().map(|r| r.guest).collect();
    assert_eq!(["Dora", "Cleo"], guests[..]);
}

#[test]
fn a_name_from_before_goes_with_its_song() {
    let (mut desk, _) = RequestDesk::restore(&saved(), find);
    let accepted = desk.waiting()[0].id.clone();
    assert_eq!(Some("c".to_owned()), desk.accept(&accepted));
    let view = QueueView { queue: &["a", "c"], ..EMPTY };
    desk.observe(view);
    assert_eq!(Some(Requester { guest: "Cleo", from_before: true }), desk.requester_of("c", view));

    desk.observe(QueueView { queue: &["c"], ..EMPTY });

    assert_eq!(None, desk.requester_of("a", view), "queued again later, it is nobody's request");
    assert!(desk.requester_of("c", view).is_some());
}

#[test]
fn a_dismissed_request_from_before_is_gone() {
    let (mut desk, _) = RequestDesk::restore(&saved(), find);
    let id = desk.waiting()[0].id.clone();

    assert!(desk.dismiss(&id));

    assert_eq!(None, desk.find(&id));
    assert_eq!(Ok(()), desk.request(asks("c", "Dora"), now(), EMPTY));
}

#[test]
fn when_the_evening_ends_no_request_is_left_and_numbers_go_on() {
    let (mut desk, _) = RequestDesk::restore(&saved(), find);
    desk.request(asks("d", "Dora"), now(), EMPTY).unwrap();
    let old = desk.waiting()[0].id.clone();

    desk.end_evening();

    assert!(desk.waiting().is_empty() && desk.mine(CLIENT, EMPTY, find).is_empty());
    assert_eq!(None, desk.requester_of("a", QueueView { queue: &["a"], ..EMPTY }));
    desk.request(asks("d", "Dora"), now(), EMPTY).unwrap();
    assert!(!desk.cancel(&old, CLIENT), "an open page cannot cancel another evening's request");
}
