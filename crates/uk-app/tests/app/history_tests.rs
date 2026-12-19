//! Not from C#: Ultrastar DJ's service has no tests of its own.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{Value, json};
use uk_app::history::History;
use uk_core::history::{Performance, SingerResult, SingingHistoryStore, SingingSession};
use uk_core::players::{MicBinding, MicChannelSide, PlayerConfig};
use uk_core::songs::ultrastar_parser::parse_song;
use uk_core::songs::{Song, StoreError};
use uk_store::{Database, SqliteSingingHistoryStore};

use crate::stage_tests::silent_stage;

fn at(hour: i64) -> DateTime<Utc> {
    "2026-12-09T10:00:00Z".parse::<DateTime<Utc>>().unwrap() + TimeDelta::hours(hour)
}

fn singer(player_id: i32, name: Option<&str>, score: i32) -> SingerResult {
    SingerResult {
        player_id,
        name: name.map(str::to_owned),
        voice: 0,
        score,
        max_score: 10_000,
        possible_score: 10_000,
        difficulty: None,
        sang: Some(true),
        mic_name: None,
    }
}

fn sung(title: &str, hour: i64, singers: Vec<SingerResult>) -> Performance {
    Performance {
        id: 0,
        song_id: title.into(),
        artist: "ABBA".into(),
        title: title.into(),
        started_at_utc: at(hour),
        sung_sec: 100.0,
        length_sec: 120.0,
        finished: true,
        difficulty: None,
        speed: 1.0,
        session_id: None,
        singers,
    }
}

fn open(folder: &tempfile::TempDir) -> History {
    let database = Arc::new(Database::open(&folder.path().join("library.db")).unwrap());
    History::open(SqliteSingingHistoryStore::new(database)).unwrap()
}

fn song(title: &str) -> Song {
    parse_song(&format!("/{title}.txt"), title, &format!("#TITLE:{title}\n#ARTIST:ABBA\n#MP3:a.mp3\n#BPM:120\nE\n")).unwrap()
}

#[test]
fn the_first_voice_opens_tonight_without_a_manual_session() {
    let folder = tempfile::tempdir().unwrap();
    let (history, stage) = (open(&folder), silent_stage());
    history.record_tonight(sung("Silent", 0, vec![]), &stage);
    assert!(history.open_session().is_none());
    history.record_tonight(sung("First", 1, vec![singer(1, Some("Ala"), 5000)]), &stage);
    assert_eq!(history.open_session().unwrap().songs, 1);
    assert_eq!(history.standings(&[])[0].name, "Ala");
    history.end_session().unwrap();
    history.start_session("Friday").unwrap();
    history.record_tonight(sung("Second", 2, vec![singer(1, Some("Jan"), 100)]), &stage);
    assert_eq!(history.open_session().unwrap().name.as_deref(), Some("Friday"));
    assert_eq!(history.standings(&[])[0].name, "Jan");
}

#[test]
fn songs_go_into_the_session_that_is_open() {
    let folder = tempfile::tempdir().unwrap();
    let (history, stage) = (open(&folder), silent_stage());
    assert_eq!(None, history.record(sung("Before", 0, vec![singer(1, None, 10)]), &stage));
    history.start_session("  New  Year ").unwrap();
    history.start_session("Another").unwrap();
    let session = history.open_session().unwrap();
    assert_eq!((Some("New Year"), 0), (session.name.as_deref(), session.songs), "one at a time");
    history.record(sung("Waterloo", 1, vec![singer(1, Some("Ala"), 5000)]), &stage);
    assert_eq!(1, history.open_session().unwrap().songs);

    let history = open(&folder);
    history.record(sung("Fernando", 2, vec![singer(1, Some("Ala"), 7000)]), &stage);
    assert_eq!(2, history.open_session().unwrap().songs, "kept over a restart");
    let standings = history.standings(&[]);
    assert_eq!(standings.len(), 1);
    assert_eq!(standings[0].name, "Ala");
    assert_eq!(standings[0].score, 12_000);
    assert_eq!(Ok(Some(session.id)), history.end_session());
    assert!(history.standings(&[]).is_empty());
    assert_eq!(Ok(None), history.end_session());
    history.start_session("").unwrap();
    history.record(sung("After", 3, vec![]), &stage);

    let mut player = PlayerConfig::new(2);
    player.mic = Some(MicBinding::new("SingStar", MicChannelSide::Left));
    player.singer_name = Some("Ola".into());
    let view = history.view(&[PlayerConfig::new(1), player]);
    let past: Vec<_> = view.past.iter().map(|s| (s.name.as_deref(), s.songs, s.ended_at_utc.is_some())).collect();
    assert_eq!([(Some("New Year"), 2, true)], past[..]);
    assert_eq!((None, 1), view.open.map(|s| (s.name, s.songs)).unwrap());
    assert!(view.has_scores);
    let singers: Vec<_> = view.singers.iter().map(|s| (s.player_id, s.name.as_deref())).collect();
    assert_eq!([(2, Some("Ola"))], singers[..], "who has a microphone");
}

/// As `packages/sofa/src/sessions-host.ts` wants it.
#[test]
fn a_sessions_summary_as_the_page_gets_it() {
    let folder = tempfile::tempdir().unwrap();
    let (history, stage) = (open(&folder), silent_stage());
    history.start_session("Party").unwrap();
    history.record(sung("Waterloo", 1, vec![singer(1, Some("Ala"), 5000), singer(2, None, 2500)]), &stage);
    let broken_off = Performance { finished: false, sung_sec: 5.0, ..sung("Fernando", 2, vec![singer(1, Some("ala"), 9000)]) };
    history.record(broken_off, &stage);

    let summary = serde_json::to_value(history.summary_of(history.open_session().unwrap().id)).unwrap();

    let scores = json!({
        "songs": [{ "artist": "ABBA", "title": "Waterloo", "startedAtUtc": "2026-12-09T11:00:00Z" }],
        "people": [
            { "personKey": person(&summary, 0), "displayName": "Ala", "points": [{ "songIndex": 0, "share": 0.5 }],
              "average": 0.5, "best": 0.5, "latest": 0.5 },
            { "personKey": person(&summary, 1), "displayName": "Microphone 2", "points": [{ "songIndex": 0, "share": 0.25 }],
              "average": 0.25, "best": 0.25, "latest": 0.25 },
        ],
        "evenings": [0],
    });
    let expected = json!({
        "songs": [
            { "artist": "ABBA", "title": "Waterloo", "startedAtUtc": "2026-12-09T11:00:00Z", "sungSec": 100.0, "finished": true,
              "speed": 1.0, "countsAsPlay": true, "singers": [
                { "displayName": "Ala", "share": 0.5, "isBest": true },
                { "displayName": "Microphone 2", "share": 0.25, "isBest": false } ] },
            { "artist": "ABBA", "title": "Fernando", "startedAtUtc": "2026-12-09T12:00:00Z", "sungSec": 5.0, "finished": false,
              "speed": 1.0, "countsAsPlay": false, "singers": [{ "displayName": "ala", "share": 0.9, "isBest": false }] },
        ],
        "best": { "displayName": "Ala", "share": 0.5, "score": 5000, "artist": "ABBA", "title": "Waterloo" },
        "singers": [
            { "personKey": person(&summary, 0), "displayName": "ala", "songs": 2, "average": 0.5, "best": 0.5 },
            { "personKey": person(&summary, 1), "displayName": "Microphone 2", "songs": 1, "average": 0.25, "best": 0.25 },
        ],
        "scores": scores,
    });
    assert_eq!(expected, summary);
    assert_eq!(scores, serde_json::to_value(history.score_lines(None)).unwrap());
    assert!(history.score_lines(Some(99)).songs.is_empty());
}

fn person(summary: &Value, index: usize) -> Value {
    summary["singers"][index]["personKey"].clone()
}

#[test]
fn plays_are_counted_again_after_a_song() {
    let folder = tempfile::tempdir().unwrap();
    let (history, stage) = (open(&folder), silent_stage());
    let library = Arc::new(vec![song("Waterloo"), song("Fernando")]);
    assert!(history.play_counts(&library).is_empty());
    let mut performance = sung("Waterloo", 1, vec![]);
    performance.song_id = library[0].id.clone();
    history.record(performance, &stage);
    let counts = history.play_counts(&library);
    assert_eq!(Some(&1), counts.get(&library[0].id));
    assert!(Arc::ptr_eq(&counts, &history.play_counts(&library)), "not counted again");
    assert!(!Arc::ptr_eq(&counts, &history.play_counts(&Arc::default())), "other songs");
}

/// A disk that is full.
struct Full;

impl SingingHistoryStore for Full {
    fn performances(&self) -> Result<Vec<Performance>, StoreError> {
        Ok(vec![])
    }
    fn sessions(&self) -> Result<Vec<SingingSession>, StoreError> {
        Ok(vec![])
    }
    fn add(&self, _: &Performance) -> Result<i64, StoreError> {
        Err(full())
    }
    fn start_session(&self, _: Option<&str>, _: DateTime<Utc>) -> Result<SingingSession, StoreError> {
        Err(full())
    }
    fn end_session(&self, _: i64, _: DateTime<Utc>) -> Result<(), StoreError> {
        Err(full())
    }
}

fn full() -> StoreError {
    std::io::Error::other("the disk is full").into()
}

#[test]
fn a_score_that_cannot_be_saved_stays_until_the_app_closes() {
    let history = History::open(Full).unwrap();
    let notice = history.record(sung("Waterloo", 1, vec![singer(1, None, 10)]), &silent_stage()).unwrap();
    assert_eq!("The score could not be saved", notice.title);
    assert!(notice.detail.contains("the disk is full"));
    assert_eq!(1, history.score_lines(None).songs.len());
    assert!(history.start_session("Party").is_err() && history.open_session().is_none());
}
