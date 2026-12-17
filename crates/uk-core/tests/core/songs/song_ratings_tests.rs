use chrono::{DateTime, TimeDelta, Utc};

use uk_core::songs::{RatingSummary, RatingsMove, Song, SongRating, SongRatings};

fn at() -> DateTime<Utc> {
    "2026-12-09T21:00:00Z".parse().unwrap()
}

fn local_as(source: &str, path: &str, title: &str, artist: &str) -> Song {
    Song {
        id: format!("{source}::{path}"),
        source_id: source.into(),
        title: title.into(),
        artist: artist.into(),
        bpm: 300.0,
        txt_path: Some(path.into()),
        ..Song::default()
    }
}

fn local(path: &str) -> Song {
    local_as("a", path, "Roxanne", "The Police")
}

fn usdb(id: i32) -> Song {
    Song { usdb_id: Some(id), txt_path: None, ..local_as("usdb", &id.to_string(), "Roxanne", "The Police") }
}

fn summary(count: usize, liked: f64, accuracy: f64) -> Option<RatingSummary> {
    Some(RatingSummary { count, liked: Some(liked), accuracy: Some(accuracy) })
}

#[test]
fn is_valid_stars_one_to_five_at_least_one() {
    for (liked, accuracy, expected) in [
        (Some(5), None, true),
        (None, Some(1), true),
        (Some(3), Some(4), true),
        (None, None, false), // nothing given
        (Some(0), Some(3), false),
        (Some(6), None, false),
        (Some(4), Some(-1), false),
    ] {
        assert_eq!(expected, SongRating::is_valid(liked, accuracy), "{liked:?} {accuracy:?}");
    }
}

#[test]
fn rate_two_phones_counts_both_and_averages() {
    let mut ratings = SongRatings::default();

    ratings.rate(&usdb(42), "phoneA", Some(5), Some(2), at());
    ratings.rate(&usdb(42), "phoneB", Some(4), Some(3), at());

    assert_eq!(summary(2, 4.5, 2.5), ratings.summary_of("usdb::42"));
}

#[test]
fn rate_same_phone_again_replaces_its_rating() {
    // The count says how many phones rated the song.
    let (mut ratings, later) = (SongRatings::default(), at() + TimeDelta::days(7));

    ratings.rate(&usdb(42), "phoneA", Some(2), Some(2), at());
    ratings.rate(&usdb(42), "phoneA", Some(5), Some(4), later);

    assert_eq!(summary(1, 5.0, 4.0), ratings.summary_of("usdb::42"));
    assert_eq!(later, ratings.of("usdb::42", "phoneA").unwrap().at_utc);
}

#[test]
fn rate_part_left_out_keeps_the_phones_earlier_stars() {
    // The phone sends each tap on its own: the accuracy tap must not wipe the "liked" one.
    let mut ratings = SongRatings::default();

    ratings.rate(&usdb(42), "phoneA", Some(4), None, at());
    let stored = ratings.rate(&usdb(42), "phoneA", None, Some(2), at());

    assert_eq!((Some(4), Some(2)), (stored.liked, stored.accuracy));
    assert_eq!(summary(1, 4.0, 2.0), ratings.summary_of("usdb::42"));
}

#[test]
fn summary_averages_each_part_over_the_phones_that_gave_it() {
    let mut ratings = SongRatings::default();

    ratings.rate(&usdb(42), "phoneA", Some(5), None, at());
    ratings.rate(&usdb(42), "phoneB", Some(3), None, at());
    ratings.rate(&usdb(42), "phoneC", None, Some(1), at());

    assert_eq!(summary(3, 4.0, 1.0), ratings.summary_of("usdb::42"));
}

#[test]
fn summary_nobody_gave_a_part_is_none() {
    let mut ratings = SongRatings::default();

    ratings.rate(&usdb(42), "phoneA", Some(5), None, at());

    assert_eq!(None, ratings.summary_of("usdb::42").unwrap().accuracy);
    assert_eq!(None, ratings.summary_of("usdb::7"));
    assert_eq!(None, ratings.of("usdb::42", "phoneB"));
}

#[test]
fn rate_keeps_artist_and_title_for_the_store() {
    let stored = SongRatings::default().rate(&local("/x/Roxanne.txt"), "phoneA", Some(3), Some(3), at());

    assert_eq!(("a::/x/Roxanne.txt", "phoneA"), (stored.song_id.as_str(), stored.client_id.as_str()));
    assert_eq!(("The Police", "Roxanne"), (stored.artist.as_str(), stored.title.as_str()));
}

#[test]
fn constructor_loads_stored_ratings() {
    let rating = |song_id: &str, client_id: &str, liked, accuracy| SongRating {
        song_id: song_id.into(),
        client_id: client_id.into(),
        liked,
        accuracy,
        at_utc: at(),
        artist: "Nena".into(),
        title: "99 Luftballons".into(),
    };
    let ratings = SongRatings::new([
        rating("usdb::1", "phoneA", Some(5), Some(5)),
        rating("usdb::1", "phoneB", Some(3), None),
        rating("usdb::2", "phoneA", None, Some(2)),
    ]);

    assert_eq!(summary(2, 4.0, 5.0).as_ref(), ratings.summaries().get("usdb::1"));
    assert_eq!(RatingSummary { count: 1, liked: None, accuracy: Some(2.0) }, ratings.summaries()["usdb::2"]);
}

#[test]
fn reattach_local_song_moved_folder_ratings_follow() {
    // A local song's id contains its path: after moving the folder its ratings must follow it.
    let (before, after) = (local("/Volumes/Old/Police/Roxanne.txt"), local("/Volumes/New/Police/Roxanne.txt"));
    let mut ratings = SongRatings::default();
    ratings.rate(&before, "phoneA", Some(5), Some(4), at());
    ratings.rate(&before, "phoneB", Some(3), Some(2), at());

    let moves = ratings.reattach(std::slice::from_ref(&after));

    assert_eq!(vec![RatingsMove { from_song_id: before.id.clone(), to_song_id: after.id.clone() }], moves);
    assert_eq!(summary(2, 4.0, 3.0), ratings.summary_of(&after.id));
    assert_eq!(None, ratings.summary_of(&before.id));
    assert_eq!(after.id, ratings.of(&after.id, "phoneA").unwrap().song_id);
}

#[test]
fn reattach_ignores_case_and_spaces() {
    let mut ratings = SongRatings::default();
    ratings.rate(&local("/old/x.txt"), "phoneA", Some(4), Some(4), at());

    assert_eq!(1, ratings.reattach(&[local_as("a", "/new/x.txt", " roxanne", "the police ")]).len());
}

#[test]
fn reattach_song_still_there_leaves_its_ratings() {
    let (rated, copy) = (local("/a/Roxanne.txt"), local("/b/Roxanne.txt"));
    let mut ratings = SongRatings::default();
    ratings.rate(&rated, "phoneA", Some(4), Some(4), at());

    assert!(ratings.reattach(&[rated, copy.clone()]).is_empty());
    assert_eq!(None, ratings.summary_of(&copy.id));
}

#[test]
fn reattach_never_moves_usdb_ratings() {
    // USDB ids are stable: a song that left the catalog (or USDB switched off) keeps its ratings for its return.
    let mut ratings = SongRatings::default();
    ratings.rate(&usdb(42), "phoneA", Some(4), Some(4), at());

    assert!(ratings.reattach(&[local("/x/Roxanne.txt")]).is_empty());
    assert!(ratings.summary_of("usdb::42").is_some());
}

#[test]
fn reattach_target_already_rated_keeps_both() {
    let (gone, present) = (local("/old/Roxanne.txt"), local("/new/Roxanne.txt"));
    let mut ratings = SongRatings::default();
    ratings.rate(&gone, "phoneA", Some(1), Some(1), at());
    ratings.rate(&present, "phoneB", Some(5), Some(5), at());

    assert!(ratings.reattach(std::slice::from_ref(&present)).is_empty());
    assert_eq!(summary(1, 5.0, 5.0), ratings.summary_of(&present.id));
    assert!(ratings.summary_of(&gone.id).is_some());
}

#[test]
fn reattach_only_within_the_same_source() {
    // A source switched off takes its songs out of the library: their ratings wait, they do not jump to a copy.
    let mut ratings = SongRatings::default();
    ratings.rate(&local("/a/Roxanne.txt"), "phoneA", Some(4), Some(4), at());
    let other_source = local_as("b", "/b/Roxanne.txt", "Roxanne", "The Police");

    assert!(ratings.reattach(std::slice::from_ref(&other_source)).is_empty());
    assert_eq!(None, ratings.summary_of(&other_source.id));
}
