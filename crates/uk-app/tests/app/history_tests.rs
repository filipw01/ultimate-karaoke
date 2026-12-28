use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{Value, json};
use uk_app::history::History;
use uk_core::history::{Performance, SingerResult, SingingHistoryStore, SingingSession};
use uk_core::players::{MicBinding, MicChannelSide, PlayerConfig};
use uk_core::songs::ultrastar_parser::parse_song;
use uk_core::songs::{Song, StoreError};
use uk_store::{Database, SqliteSingingHistoryStore};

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

fn open_at(folder: &tempfile::TempDir, now: DateTime<Utc>) -> History {
    let database = Arc::new(Database::open(&folder.path().join("library.db")).unwrap());
    History::open_at(SqliteSingingHistoryStore::new(database), now).unwrap()
}

/// Ala sings at `at`, for 100 s.
fn voiced(title: &str, at: DateTime<Utc>) -> Performance {
    Performance { started_at_utc: at, ..sung(title, 0, vec![singer(1, Some("Ala"), 5000)]) }
}

fn minutes(minutes: i64) -> TimeDelta {
    TimeDelta::minutes(minutes)
}

fn utc(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
}

#[test]
fn the_first_voice_opens_tonight() {
    let folder = tempfile::tempdir().unwrap();
    let history = open_at(&folder, at(0));
    history.record_tonight(sung("Silent", 0, vec![]));
    assert!(history.open_session().is_none());
    history.record_tonight(sung("First", 1, vec![singer(1, Some("Ala"), 5000)]));
    let tonight = history.open_session().unwrap();
    assert_eq!((None, 1, utc(at(1))), (tonight.name, tonight.songs, tonight.started_at_utc), "opened when its song began");
    assert_eq!(history.standings(&[])[0].name, "Ala");
}

/// The owner's rule (2026-12-19): an evening is over when no song has been sung for six hours.
#[test]
fn an_evening_ends_six_hours_after_its_last_song_and_the_next_song_opens_another() {
    let folder = tempfile::tempdir().unwrap();
    let history = open_at(&folder, at(0));
    history.record_tonight(voiced("First", at(1)));
    let tonight = history.open_session().unwrap();
    let first_ended = at(1) + TimeDelta::seconds(100);
    let second = first_ended + minutes(5 * 60 + 59);
    history.record_tonight(voiced("5 h 59 min later", second));
    assert_eq!((tonight.id, 2), history.open_session().map(|s| (s.id, s.songs)).unwrap(), "the same evening");

    let second_ended = second + TimeDelta::seconds(100);
    history.record_tonight(voiced("6 h 1 min later", second_ended + minutes(6 * 60 + 1)));
    let next = history.open_session().unwrap();
    assert!(next.id != tonight.id && next.songs == 1, "a new evening");
    let past = &history.view(&[]).past[0];
    assert_eq!(
        (tonight.id, 2, Some(utc(second_ended))),
        (past.id, past.songs, past.ended_at_utc.clone()),
        "ended at its last song"
    );
    assert_eq!(5000, history.standings(&[])[0].score, "Tonight is the new evening only");
}

#[test]
fn an_evening_ended_by_hand_keeps_its_songs_and_the_next_song_opens_another() {
    let folder = tempfile::tempdir().unwrap();
    let history = open_at(&folder, at(0));
    assert_eq!(Ok(None), history.end_evening(at(0)), "none is open");
    assert_eq!(None, history.last_evening());
    history.record_tonight(voiced("First", at(1)));
    assert_eq!(Some(at(1) + TimeDelta::seconds(100)), history.last_evening(), "open: its last song");
    let tonight = history.open_session().unwrap();
    let now = at(1) + minutes(10);
    assert_eq!(Ok(Some(i64::from(tonight.id))), history.end_evening(now));
    assert!(history.open_session().is_none() && history.standings(&[]).is_empty() && !history.is_evening_on(now));
    let past = &history.view(&[]).past[0];
    assert_eq!((tonight.id, 1, Some(utc(now))), (past.id, past.songs, past.ended_at_utc.clone()));
    assert_eq!(1, history.summary_of(tonight.id).songs.len());
    assert_eq!(Ok(None), history.end_evening(now), "it ends once");
    assert_eq!(Some(now), history.last_evening());

    history.record_tonight(voiced("A minute later", now + minutes(1)));
    let next = history.open_session().unwrap();
    assert!(next.id != tonight.id && next.songs == 1, "a new evening");
    drop(history);
    assert_eq!(Some(utc(now)), open_at(&folder, now + minutes(5)).view(&[]).past[0].ended_at_utc, "kept over a restart");
}

#[test]
fn an_evening_that_was_over_already_ends_at_its_last_song_also_by_hand() {
    let folder = tempfile::tempdir().unwrap();
    let history = open_at(&folder, at(0));
    history.record_tonight(voiced("Only", at(1)));
    let ended = at(1) + TimeDelta::seconds(100);
    assert!(history.is_evening_on(ended + minutes(5 * 60 + 59)) && !history.is_evening_on(ended + minutes(6 * 60)));
    history.end_evening(ended + minutes(7 * 60)).unwrap();
    assert_eq!(Some(utc(ended)), history.view(&[]).past[0].ended_at_utc);
}

#[test]
fn a_party_past_midnight_stays_one_evening() {
    let folder = tempfile::tempdir().unwrap();
    let history = open_at(&folder, at(0));
    let late: DateTime<Utc> = "2026-12-09T23:30:00Z".parse().unwrap();
    history.record_tonight(voiced("Before midnight", late));
    history.record_tonight(voiced("After midnight", late + minutes(3 * 60)));
    assert_eq!(2, history.open_session().unwrap().songs);
    assert!(history.view(&[]).past.is_empty());
}

#[test]
fn over_a_restart_the_evening_stays_open_until_six_hours_passed() {
    let folder = tempfile::tempdir().unwrap();
    open_at(&folder, at(0)).record_tonight(voiced("Before the restart", at(1)));
    let ended = at(1) + TimeDelta::seconds(100);

    let soon = open_at(&folder, ended + minutes(5 * 60 + 59));
    assert_eq!(1, soon.open_session().unwrap().songs, "kept over a restart");
    drop(soon);
    let later = open_at(&folder, ended + minutes(6 * 60 + 1));
    assert!(later.open_session().is_none(), "the app started after the evening was over");
    assert_eq!(Some(utc(ended)), later.view(&[]).past[0].ended_at_utc);
    later.record_tonight(voiced("Next evening", ended + minutes(6 * 60 + 2)));
    assert_eq!(1, later.open_session().unwrap().songs);
}

#[test]
fn old_hand_made_sessions_keep_their_names_and_bounds() {
    let folder = tempfile::tempdir().unwrap();
    let database = Arc::new(Database::open(&folder.path().join("library.db")).unwrap());
    let store = SqliteSingingHistoryStore::new(database.clone());
    // One with a long pause inside, then one right after it
    let party = store.start_session(Some("New Year"), at(0)).unwrap();
    for hour in [1, 9] {
        store.add(&Performance { session_id: Some(party.id), ..voiced("Party", at(hour)) }).unwrap();
    }
    store.end_session(party.id, at(10)).unwrap();
    let after = store.start_session(Some("After party"), at(10)).unwrap();
    store.add(&Performance { session_id: Some(after.id), ..voiced("After", at(10)) }).unwrap();
    store.end_session(after.id, at(11)).unwrap();

    let history = History::open_at(SqliteSingingHistoryStore::new(database), at(30)).unwrap();
    let past: Vec<_> = history.view(&[]).past.iter().map(|s| (s.name.clone(), s.songs, s.ended_at_utc.clone())).collect();
    assert_eq!(
        vec![(Some("After party".to_owned()), 1, Some(utc(at(11)))), (Some("New Year".to_owned()), 2, Some(utc(at(10))))],
        past
    );
    assert_eq!(vec![0, 2], history.score_lines(None).evenings, "the history groups by them");
}

#[test]
fn a_song_without_a_voice_goes_into_no_evening() {
    let folder = tempfile::tempdir().unwrap();
    let history = open_at(&folder, at(0));
    assert_eq!(None, history.record(sung("Before", 0, vec![singer(1, None, 10)])));
    assert!(history.open_session().is_none());

    let mut player = PlayerConfig::new(2);
    player.mic = Some(MicBinding::new("SingStar", MicChannelSide::Left));
    player.singer_name = Some("Ola".into());
    let view = history.view(&[PlayerConfig::new(1), player]);
    assert!(view.has_scores && view.open.is_none() && view.past.is_empty());
    let singers: Vec<_> = view.singers.iter().map(|s| (s.player_id, s.name.as_deref())).collect();
    assert_eq!([(2, Some("Ola"))], singers[..], "who has a microphone");
}

/// As `packages/sofa/src/sessions-host.ts` wants it.
#[test]
fn a_sessions_summary_as_the_page_gets_it() {
    let folder = tempfile::tempdir().unwrap();
    let history = open_at(&folder, at(0));
    history.record_tonight(sung("Waterloo", 1, vec![singer(1, Some("Ala"), 5000), singer(2, None, 2500)]));
    let broken_off = Performance { finished: false, sung_sec: 5.0, ..sung("Fernando", 2, vec![singer(1, Some("ala"), 9000)]) };
    history.record(broken_off);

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
    let history = open(&folder);
    let library = Arc::new(vec![song("Waterloo"), song("Fernando")]);
    assert!(history.play_counts(&library).is_empty());
    let mut performance = sung("Waterloo", 1, vec![]);
    performance.song_id = library[0].id.clone();
    history.record(performance);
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
    fn remove_session(&self, _: i64) -> Result<bool, StoreError> {
        Err(full())
    }
}

fn full() -> StoreError {
    std::io::Error::other("the disk is full").into()
}

#[test]
fn a_score_that_cannot_be_saved_stays_until_the_app_closes() {
    let history = History::open(Full).unwrap();
    let notice = history.record(sung("Waterloo", 1, vec![singer(1, None, 10)])).unwrap();
    assert_eq!("The score could not be saved", notice.title);
    assert!(notice.detail.contains("the disk is full"));
    assert_eq!(1, history.score_lines(None).songs.len());
    history.record_tonight(sung("Fernando", 2, vec![singer(1, None, 10)]));
    assert!(history.open_session().is_none(), "no evening on a full disk");
}

#[test]
fn a_removed_session_is_in_no_chart_average_or_count_and_the_other_is_as_it_was() {
    let folder = tempfile::tempdir().unwrap();
    let history = open_at(&folder, at(0));
    history.record_tonight(voiced("Waterloo", at(1)));
    history.record_tonight(voiced("SOS", at(1) + minutes(5)));
    history.end_evening(at(2)).unwrap();
    history.record_tonight(Performance { singers: vec![singer(1, Some("Ala"), 9000)], ..voiced("Waterloo", at(20)) });
    // Their ids are their titles, as in what was sung
    let library = Arc::new(["Waterloo", "SOS"].map(|title| Song { id: title.into(), ..song(title) }).to_vec());
    let plays = |history: &History| {
        let counts = history.play_counts(&library);
        library.iter().map(|song| counts.get(&song.title).copied().unwrap_or(0)).collect::<Vec<_>>()
    };
    assert_eq!([2, 1], plays(&history)[..]);
    let (open, past) = (history.open_session().unwrap(), history.view(&[]).past[0].clone());
    let other = (history.summary_of(open.id), history.score_lines(Some(open.id)));

    assert_eq!(Ok(false), history.remove_session(open.id), "an open one can only be ended");
    assert_eq!(Ok(true), history.remove_session(past.id));
    assert_eq!(Ok(false), history.remove_session(past.id), "it goes once");

    let check = |history: &History| {
        assert_eq!([1, 0], plays(history)[..]);
        assert!(history.view(&[]).past.is_empty() && history.summary_of(past.id).songs.is_empty());
        assert_eq!(other, (history.summary_of(open.id), history.score_lines(Some(open.id))));
        let all = history.score_lines(None);
        assert_eq!((1, 1, 0.9, 0.9), (all.songs.len(), all.people[0].points.len(), all.people[0].average, all.people[0].best));
    };
    check(&history);
    drop(history);
    check(&open_at(&folder, at(21)));
}

#[test]
fn a_session_without_a_song_can_be_removed_and_leaves_no_scores() {
    let folder = tempfile::tempdir().unwrap();
    let database = Arc::new(Database::open(&folder.path().join("library.db")).unwrap());
    let store = SqliteSingingHistoryStore::new(database);
    let empty = store.start_session(None, at(0)).unwrap();
    store.end_session(empty.id, at(1)).unwrap();
    let history = open_at(&folder, at(2));

    assert_eq!(Ok(true), history.remove_session(empty.id as i32));

    let view = history.view(&[]);
    assert!(view.past.is_empty() && !view.has_scores);
    drop(history);
    assert!(open_at(&folder, at(3)).view(&[]).past.is_empty());
}

#[test]
fn all_eight_singers_are_in_the_evening_the_history_and_the_ranking() {
    let folder = tempfile::tempdir().unwrap();
    let names: Vec<String> = (1..=8).map(|id| format!("Singer {id}")).collect();
    {
        let history = open_at(&folder, at(0));
        let singers = (1..).zip(&names).map(|(id, name)| singer(id, Some(name), 1000 * id)).collect();
        history.record_tonight(sung("Choir", 1, singers));
    }
    let history = open_at(&folder, at(2));
    let ranked: Vec<(String, i64)> = history.standings(&[]).into_iter().map(|s| (s.name, s.score)).collect();
    let expected: Vec<(String, i64)> = (1..=8).rev().map(|id| (format!("Singer {id}"), 1000 * id)).collect();
    assert_eq!(ranked, expected);
    let evening = history.open_session().unwrap();
    assert_eq!(evening.songs, 1);
    assert_eq!(history.score_lines(None).people.len(), 8);
}
