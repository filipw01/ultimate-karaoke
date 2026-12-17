//! Not from C#: what the services answer after Ultrastar DJ's data folder in `$DJ_DATA` was taken over, as on a first
//! start. Skipped without it. Nothing in the folder is changed. Prints numbers only.
//!
//! `DJ_DATA=… cargo test -p uk-app real_dj_data -- --nocapture`

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use uk_app::history::History;
use uk_app::ratings::Ratings;
use uk_core::history::SingingHistoryStore;
use uk_core::songs::{SongRatingStore, SongRepository};
use uk_store::{Database, SqliteSingingHistoryStore, SqliteSongRatingStore, SqliteSongRepository, import_ultrastar_dj_history};

#[test]
fn what_was_sung_and_rated_in_ultrastar_dj_shows() {
    let Some(data) = std::env::var_os("DJ_DATA").map(PathBuf::from) else { return };
    let folder = tempfile::tempdir().unwrap();
    let copy = folder.path().join("dj.db");
    fs::copy(data.join("library.db"), &copy).unwrap();
    let theirs = Arc::new(Database::open(&copy).unwrap());
    let (there, songs) =
        (SqliteSingingHistoryStore::new(theirs.clone()), SqliteSongRepository::new(theirs.clone()).all().unwrap());
    let (sessions, sung) = (there.sessions().unwrap(), there.performances().unwrap());
    let ratings = SqliteSongRatingStore::new(theirs).all().unwrap();

    let ours = Arc::new(Database::open(&folder.path().join("library.db")).unwrap());
    println!("{:?}", import_ultrastar_dj_history(&data, &ours).unwrap());
    let history = History::open(SqliteSingingHistoryStore::new(ours.clone())).unwrap();
    let rated = Ratings::open(SqliteSongRatingStore::new(ours)).unwrap();

    let view = history.view(&[]);
    let shown: Vec<_> = view.open.iter().chain(&view.past).collect();
    assert_eq!(sessions.len(), shown.len());
    assert_eq!(!sung.is_empty(), view.has_scores);
    for session in shown {
        let of_it = sung.iter().filter(|p| p.session_id.is_some_and(|id| id == i64::from(session.id))).count();
        let summary = history.summary_of(session.id);
        assert_eq!((of_it as u32, of_it), (session.songs, summary.songs.len()));
        let (singers, best) = (summary.singers.len(), summary.best.map(|best| best.share));
        println!("A session: {of_it} songs, {singers} singers, best {best:?}, {} lines", summary.scores.people.len());
    }
    let lines = history.score_lines(None);
    println!("All: {} songs in the chart, {} lines, {} evenings", lines.songs.len(), lines.people.len(), lines.evenings.len());
    let in_chart = sung.iter().filter(|p| p.counts_as_play() && p.heard().any(|s| s.share().is_some()));
    assert_eq!(in_chart.count(), lines.songs.len(), "a song stopped early is only in its session's list");

    let songs = Arc::new(songs);
    let plays = history.play_counts(&songs);
    let counted = sung.iter().filter(|p| p.counts_as_play() && songs.iter().any(|song| song.id == p.song_id)).count();
    println!("The library's plays: {} on {} songs", plays.values().sum::<usize>(), plays.len());
    assert_eq!(counted, plays.values().sum::<usize>());

    rated.library_changed(&songs);
    let stars = rated.summaries();
    println!("The library's stars: {:?}", stars.values().collect::<Vec<_>>());
    assert_eq!(ratings.len(), stars.values().map(|summary| summary.count).sum::<usize>());
    assert!(stars.keys().all(|id| songs.iter().any(|song| song.id == *id)), "on songs of the library");
}
