use std::collections::HashMap;
use std::sync::Arc;

use uk_core::history::{Performance, play_counts};
use uk_core::songs::{Song, SongOrder, SongQuery, SongSort};

fn song(id: &str, artist: &str, title: &str) -> Song {
    let (source, rest) = id.split_once("::").unwrap();
    Song {
        id: id.into(),
        source_id: source.into(),
        artist: artist.into(),
        title: title.into(),
        bpm: 300.0,
        usdb_id: if source == "usdb" { rest.parse().ok() } else { None },
        ..Song::default()
    }
}

/// Of a song of 200 s.
fn sung(song_id: &str, sung_sec: f64) -> Performance {
    let at = "2026-12-09T20:00:00Z".parse().unwrap();
    Performance { song_id: song_id.into(), ..super::performance("t", at, sung_sec, 200.0) }
}

fn sung_as(song_id: &str, artist: &str, title: &str) -> Performance {
    Performance { artist: artist.into(), title: title.into(), ..sung(song_id, 150.0) }
}

#[test]
fn of_counts_only_plays_half_way_or_sung_through() {
    let library = [song("party::roxanne.txt", "The Police", "Roxanne"), song("usdb::7", "Nena", "99 Luftballons")];
    let history = [
        sung("party::roxanne.txt", 100.0),
        sung("party::roxanne.txt", 99.0),
        Performance { finished: true, ..sung("party::roxanne.txt", 30.0) },
        sung("usdb::7", 12.0),
    ];

    assert_eq!(HashMap::from([("party::roxanne.txt".to_owned(), 2)]), *play_counts(&history, &library));
}

#[test]
fn of_a_moved_folder_keeps_its_plays_within_the_same_source() {
    // The txt moved inside the "party" folder: new id, same source, artist and title.
    let library = [song("party::80s/roxanne.txt", "The Police", "Roxanne"), song("other::roxanne.txt", "The Police", "Roxanne")];
    let history = [sung_as("party::roxanne.txt", "the police ", "ROXANNE"), sung("party::80s/roxanne.txt", 150.0)];

    assert_eq!(HashMap::from([("party::80s/roxanne.txt".to_owned(), 2)]), *play_counts(&history, &library));
}

#[test]
fn of_a_gone_song_keeps_its_own_id_and_usdb_ids_never_move() {
    let library = [song("usdb::8", "Nena", "99 Luftballons")];
    let history = [sung_as("usdb::7", "Nena", "99 Luftballons"), sung("gone::x.txt", 150.0)];

    let expected = HashMap::from([("usdb::7".to_owned(), 1), ("gone::x.txt".to_owned(), 1)]);
    assert_eq!(expected, *play_counts(&history, &library));
}

#[test]
fn song_query_sort_by_plays_never_played_count_as_zero() {
    let songs = Arc::new(vec![song("a::1", "A", "One"), song("a::2", "B", "Two"), song("a::3", "C", "Three")]);
    let counts = |of_two| Arc::new(HashMap::from([("a::2".to_owned(), of_two), ("a::3".to_owned(), 1)]));
    let titles = |found: Vec<&Song>| found.into_iter().map(|s| s.title.clone()).collect::<Vec<_>>();
    let most = SongQuery { sort_by: SongSort::Plays, descending: true, play_counts: counts(5), ..SongQuery::default() };
    let fewest = SongQuery { descending: false, ..most.clone() };

    assert_eq!(vec!["Two", "Three", "One"], titles(most.apply(&songs, str::to_owned)));
    assert_eq!(vec!["One", "Three", "Two"], titles(fewest.apply(&songs, str::to_owned)));

    // Not from C#: a kept order notices that a song was sung.
    let mut order = SongOrder::default();
    assert_eq!(vec!["Two", "Three", "One"], titles(order.apply(&most, &songs, str::to_owned)));
    let now = SongQuery { play_counts: counts(0), ..most };
    assert_eq!(vec!["Three", "One", "Two"], titles(order.apply(&now, &songs, str::to_owned)));
}
