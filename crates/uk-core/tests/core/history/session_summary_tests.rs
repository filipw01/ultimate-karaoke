use chrono::{DateTime, TimeDelta, Utc};

use super::singer;
use uk_core::history::{Performance, SessionSummary, SingerResult, SingerStats};

/// Of a song of 200 s.
fn song(minute: i64, title: &str, sung_sec: f64, singers: &[SingerResult]) -> Performance {
    let first: DateTime<Utc> = "2026-12-09T20:00:00Z".parse().unwrap();
    Performance {
        id: minute,
        finished: sung_sec >= 200.0,
        session_id: Some(1),
        singers: singers.to_vec(),
        ..super::performance(title, first + TimeDelta::minutes(minute), sung_sec, 200.0)
    }
}

fn stats(person_key: &str, display_name: &str, songs: usize, average: f64, best: f64) -> SingerStats {
    SingerStats {
        person_key: person_key.into(),
        display_name: display_name.into(),
        songs,
        average: Some(average),
        best: Some(best),
    }
}

/// Who, and with which song.
fn best(summary: &SessionSummary) -> Option<(String, &str)> {
    let best = summary.best.as_ref()?;
    Some((best.singer.display_name(), summary.songs[best.song_index].title.as_str()))
}

#[test]
fn of_songs_in_order_best_result_and_each_singers_average() {
    let summary = SessionSummary::of(&[
        song(10, "Roxanne", 200.0, &[singer(1, Some("Anna"), 6000, 10000), singer(2, Some("Ben"), 8000, 10000)]),
        song(0, "Lovefool", 200.0, &[singer(1, Some("anna"), 9000, 10000)]),
        song(20, "Wonderwall", 30.0, &[singer(2, Some("Ben"), 3000, 3000)]), // stopped early: listed, never the best
    ]);

    assert_eq!(vec!["Lovefool", "Roxanne", "Wonderwall"], summary.songs.iter().map(|p| &p.title).collect::<Vec<_>>());
    assert_eq!(Some(("anna".into(), "Lovefool")), best(&summary));
    assert_eq!(vec![stats("BEN", "Ben", 2, 0.8, 0.8), stats("ANNA", "Anna", 2, 0.75, 0.9)], summary.singers);
}

#[test]
fn of_a_player_who_never_sang_is_not_in_it_nor_in_the_averages() {
    let summary = SessionSummary::of(&[
        song(0, "Sung", 200.0, &[singer(1, Some("Anna"), 6000, 10000), singer(2, None, 0, 10000)]),
        song(5, "Mic on only", 200.0, &[singer(1, Some("Anna"), 0, 10000)]),
    ]);

    assert_eq!(vec![stats("ANNA", "Anna", 1, 0.6, 0.6)], summary.singers);
    assert_eq!(2, summary.songs.len());
}

#[test]
fn of_equal_shares_more_points_win_then_the_earlier_song() {
    let summary = SessionSummary::of(&[
        song(0, "Short", 200.0, &[singer(1, Some("Anna"), 4000, 5000)]),
        song(5, "Long", 200.0, &[singer(2, Some("Ben"), 8000, 10000)]),
        song(9, "Again", 200.0, &[singer(3, Some("Cleo"), 8000, 10000)]),
    ]);

    assert_eq!(Some(("Ben".into(), "Long")), best(&summary));
}

#[test]
fn of_only_stopped_songs_no_best_singers_without_average_last() {
    let by_mistake = SingerResult { sang: Some(true), ..singer(1, None, 0, 0) };
    let summary = SessionSummary::of(&[
        song(0, "Started by mistake", 3.0, &[by_mistake]),
        song(1, "Halfway", 100.0, &[singer(2, Some("Ben"), 5000, 10000)]),
    ]);

    assert_eq!(Some(("Ben".into(), "Halfway")), best(&summary));
    let averages: Vec<_> = summary.singers.iter().map(|s| (s.display_name.as_str(), s.average)).collect();
    assert_eq!(vec![("Ben", Some(0.5)), ("Microphone 1", None)], averages);
    let stopped = song(0, "x", 10.0, &[singer(1, Some("Anna"), 900, 1000)]);
    assert_eq!(None, SessionSummary::of(&[stopped]).best);
}

#[test]
fn of_no_songs_empty() {
    assert_eq!(SessionSummary::default(), SessionSummary::of(&[]));
}

#[test]
fn tonight_follows_the_singer_across_mics_and_keeps_unnamed_voices_separate() {
    use uk_core::players::{MicMark, PlayerConfig};
    use uk_core::screens::Standing;
    let songs = [
        song(1, "First", 200.0, &[singer(1, Some("Ola"), 4000, 9000), singer(2, None, 5000, 9000)]),
        song(2, "Second", 30.0, &[singer(2, Some("OLA"), 2000, 3000), singer(1, None, 900, 3000), singer(3, None, 0, 3000)]),
    ];
    let red = PlayerConfig { mic_name: Some("Red".into()), mark: MicMark::Striped, ..PlayerConfig::new(2) };
    let rows = Standing::ranked(&songs, &[red]);
    assert_eq!(rows.len(), 3);
    assert_eq!((rows[0].name.as_str(), rows[0].score, rows[0].mark), ("OLA", 6000, MicMark::Striped));
    assert_eq!((rows[1].name.as_str(), rows[1].score), ("Red", 5000));
    assert_eq!(rows[2].score, 900);
}
