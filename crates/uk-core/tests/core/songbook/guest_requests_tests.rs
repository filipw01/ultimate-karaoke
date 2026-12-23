use chrono::{DateTime, Utc};
use uk_core::songbook::GuestRequestStatus::{self, *};
use uk_core::songbook::{GuestRequests, NewRequest, QueueView};

fn now() -> DateTime<Utc> {
    "2026-10-06T22:00:00Z".parse().unwrap()
}

const EMPTY: QueueView = QueueView { queue: &[], active_index: None, loaded_song_id: None };

/// The usual case: the active queue entry is the loaded song.
fn playing<'a>(queue: &'a [&'a str], active: usize) -> QueueView<'a> {
    loaded(queue, Some(active), queue[active])
}

fn loaded<'a>(queue: &'a [&'a str], active_index: Option<usize>, song_id: &'a str) -> QueueView<'a> {
    QueueView { queue, active_index, loaded_song_id: Some(song_id) }
}

/// Requests a song; the request's id is the song's. Gives the refusal's code, if refused.
fn ask(g: &mut GuestRequests, song_id: &str, guest: &str, client_id: &str, view: QueueView) -> Option<String> {
    g.add(song_id.to_owned(), NewRequest { song_id, guest, client_id }, now(), view).err().map(|refusal| refusal.to_string())
}

fn asked_by_reto(song_ids: &[&str]) -> GuestRequests {
    let mut g = GuestRequests::default();
    for song_id in song_ids {
        assert_eq!(None, ask(&mut g, song_id, "Reto", "phoneA", EMPTY));
    }

    g
}

fn status(g: &GuestRequests, id: &str, view: QueueView) -> GuestRequestStatus {
    g.get(id).unwrap().status(view)
}

#[test]
fn request_waits_until_the_host_decides() {
    let g = asked_by_reto(&["song1"]);

    assert_eq!(Waiting, status(&g, "song1", EMPTY));
    assert_eq!(1, g.waiting().count());
}

#[test]
fn same_song_twice_is_refused() {
    let mut g = GuestRequests::default();
    ask(&mut g, "song1", "Anna", "phoneB", EMPTY);

    assert_eq!(Some("requested_by|Anna"), ask(&mut g, "song1", "Reto", "phoneA", EMPTY).as_deref());
    assert_eq!(Some("mine"), ask(&mut g, "song1", "Anna", "phoneB", EMPTY).as_deref());
}

#[test]
fn song_already_queued_or_on_stage_is_refused() {
    let mut g = GuestRequests::default();
    let queue = ["a", "b", "song1"];

    assert_eq!(Some("queued|2"), ask(&mut g, "song1", "Reto", "phoneA", playing(&queue, 0)).as_deref());
    assert_eq!(Some("onstage"), ask(&mut g, "a", "Reto", "phoneA", playing(&queue, 0)).as_deref());
    assert_eq!(None, ask(&mut g, "a", "Reto", "phoneA", playing(&queue, 1))); // already sung: may come again
}

#[test]
fn a_guest_may_have_any_number_of_open_requests() {
    let queue = ["q1", "q2", "q3", "q4", "q5"];
    let mut g = asked_by_reto(&queue);
    for id in queue {
        g.accept(id);
    }

    // Five of theirs already in the queue, ten more waiting for the host: none refused.
    let in_the_queue = QueueView { queue: &queue, active_index: None, loaded_song_id: None };
    for i in 1..=10 {
        assert_eq!(None, ask(&mut g, &format!("w{i}"), "Reto", "phoneA", in_the_queue));
    }

    assert_eq!(15, g.of("phoneA").count());
    assert_eq!(10, g.waiting().count());
}

#[test]
fn cancel_only_own_and_only_while_waiting() {
    let mut g = asked_by_reto(&["song1"]);

    assert!(!g.cancel("song1", "phoneB"));
    g.accept("song1");
    assert!(!g.cancel("song1", "phoneA"));

    ask(&mut g, "song2", "Reto", "phoneA", EMPTY);
    assert!(g.cancel("song2", "phoneA"));
    assert_eq!(0, g.waiting().count());
}

#[test]
fn accepted_follows_the_queue_queued_on_stage_sung() {
    let mut g = asked_by_reto(&["song1"]);
    g.accept("song1");
    let queue = ["a", "b", "song1", "c"];

    assert_eq!(Queued { position: 2 }, status(&g, "song1", playing(&queue, 0)));

    g.observe(Some("song1"));
    assert_eq!(OnStage, status(&g, "song1", playing(&queue, 2)));
    assert_eq!(Some("Reto"), g.requester_of("song1", playing(&queue, 2)));

    assert_eq!(Sung, status(&g, "song1", playing(&queue, 3)));
    assert_eq!(None, g.requester_of("song1", playing(&queue, 3)));
}

#[test]
fn dismissed_or_removed_before_singing_is_declined() {
    let mut g = asked_by_reto(&["s1", "s2"]);
    g.dismiss("s1");
    g.accept("s2");

    assert_eq!(Declined, status(&g, "s1", EMPTY));
    assert_eq!(Declined, status(&g, "s2", playing(&["x"], 0))); // the host took it out of the queue
}

#[test]
fn on_stage_ends_when_another_song_is_loaded_even_from_the_library() {
    // Bug: the request stayed "on stage" after the host loaded the next song from the library — the queue's active
    // entry does not move then. On stage = loaded in the Game Player.
    let mut g = asked_by_reto(&["song1"]);
    g.accept("song1");
    let queue = ["song1"];

    g.observe(Some("song1"));
    assert_eq!(OnStage, status(&g, "song1", playing(&queue, 0)));

    let from_library = loaded(&queue, Some(0), "fromLibrary");
    assert_eq!(Sung, status(&g, "song1", from_library));
    assert_eq!(None, g.requester_of("song1", from_library));
}

#[test]
fn loaded_straight_into_the_player_on_stage_then_sung_without_the_queue() {
    // The host loads a request directly (not via the queue): accepted once it is loaded.
    let mut g = asked_by_reto(&["song1"]);
    g.accept("song1");
    g.observe(Some("song1"));

    assert_eq!(OnStage, status(&g, "song1", loaded(&[], None, "song1")));
    assert_eq!(Some("Reto"), g.requester_of("song1", loaded(&[], None, "song1")));
    assert_eq!(Sung, status(&g, "song1", loaded(&[], None, "next")));
}
