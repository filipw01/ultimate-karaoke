use uk_core::queue::Playlist;
use uk_core::songs::Song;

fn queue(ids: &[&str]) -> Playlist {
    let mut q = Playlist::default();
    for id in ids {
        q.add(Song { id: (*id).to_owned(), ..Song::default() });
    }

    q
}

fn ids(q: &Playlist) -> Vec<&str> {
    q.items().iter().map(|s| s.id.as_str()).collect()
}

#[test]
fn add_remove_maintains_order_and_raises_changed() {
    let mut q = queue(&["a", "b"]);
    q.remove("a");

    assert_eq!(vec!["b"], ids(&q));
    assert_eq!(3, q.revision());
}

#[test]
fn move_swaps_neighbours_and_follows_active() {
    let mut q = queue(&["a", "b", "c"]);
    q.set_active(Some("b"));

    q.move_up("b");
    assert_eq!(vec!["b", "a", "c"], ids(&q));
    assert_eq!(Some(0), q.active_index());

    q.move_up("b"); // already first → no-op
    q.move_down("c"); // already last → no-op
    assert_eq!(vec!["b", "a", "c"], ids(&q));
}

#[test]
fn removing_before_active_shifts_active_index() {
    let mut q = queue(&["a", "b"]);
    q.set_active(Some("b"));

    q.remove("a");

    assert_eq!(Some(0), q.active_index());
    assert_eq!("b", q.active_song().unwrap().id);
}

#[test]
fn next_is_song_after_active() {
    let mut q = queue(&["a", "b"]);

    assert_eq!("a", q.next().unwrap().id);
    q.set_active(Some("a"));
    assert_eq!("b", q.next().unwrap().id);
    q.set_active(Some("b"));
    assert!(q.next().is_none());
}

/// Not in C#: the active song itself is removed — the one before it counts as active, so `next` is the one after it.
#[test]
fn removing_the_active_song_keeps_the_place_in_the_queue() {
    let mut q = queue(&["a", "b", "c"]);
    q.set_active(Some("b"));
    q.remove("b");
    assert_eq!("c", q.next().unwrap().id);

    q.set_active(Some("a"));
    q.remove("a");
    assert_eq!(None, q.active_index());
    assert_eq!("c", q.next().unwrap().id);
}
