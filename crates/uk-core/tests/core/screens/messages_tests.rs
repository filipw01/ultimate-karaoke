//! The messages as the view reads them, compared with its own types.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use uk_core::game::{Difficulty, LyricsHiding};
use uk_core::playback::PlaybackState;
use uk_core::players::MicMark;
use uk_core::screens::*;
use uk_core::songs::{LyricLine, Note, NoteTrack, NoteType};
use uk_core::timing::SongTimeline;

const VIEW_TYPES: &str = include_str!("../../../../../packages/game-view/src/messages.ts");

fn anna() -> ScreenPlayer {
    ScreenPlayer {
        player_id: 1,
        name: "Anna".into(),
        mic_name: "Microphone 1".into(),
        color: "blue".into(),
        mark: MicMark::Striped,
        phone: false,
        singer_name: Some("Anna".into()),
        given_mic_name: None,
    }
}

/// One message of each type, with everything filled in.
fn one_of_each() -> Vec<(&'static str, GameMessage)> {
    let track = NoteTrack::new(0, vec![LyricLine::new(0, vec![Note::new(NoteType::Golden, 4, 2, 7, "la ")])]);
    vec![
        (
            "SettingsMessage",
            GameMessage::Settings(ScreenSettings {
                note_bar_style: NoteBarStyle::White,
                hide_grid_lines: true,
                reduce_effects: false,
            }),
        ),
        (
            "DisplayMessage",
            GameMessage::Display(DisplayMessage {
                players: vec![anna()],
                songbook: Some(SongbookCode { qr: vec![vec![true, false]], pin: Some("1234".into()) }),
            }),
        ),
        (
            "SongMessage",
            GameMessage::Song(SongMessage {
                title: "T".into(),
                artist: "A".into(),
                bpm: 120.0,
                gap_ms: 1000.0,
                timeline: Some(SongTimeline { start_sec: 0.0, end_sec: 5.0 }),
                voices: vec![track],
                lanes: vec![Lane { player: anna(), voice: 0, voice_name: None, mic_delay_ms: 140.0 }],
                hide_notes: true,
                hide_points: true,
                next_title: Some("Next".into()),
            }),
        ),
        ("LyricsMessage", GameMessage::Lyrics(LyricsMessage { hiding: LyricsHiding::LastWord })),
        (
            "StageMessage",
            GameMessage::Stage(StageMessage { state: PlaybackState::Countdown, countdown: 3, speed_drop: 0, has_video: false }),
        ),
        (
            "TickMessage",
            GameMessage::Tick(TickMessage {
                at_core_sec: 812.5,
                display_sec: 63.0,
                clock_sec: 63.25,
                speed: 1.0,
                running: true,
                scores: vec![4120],
                levels: vec![0.5],
                silent: vec![0],
                beats: vec![
                    SungBeat { lane: 0, beat: 395, correct: true, row_pitch: 7.0 },
                    SungBeat { lane: 1, beat: -2, correct: false, row_pitch: 4.25 },
                ],
            }),
        ),
        ("PhraseMessage", GameMessage::Phrase(PhraseMessage { lane: 0, at_sec: 12.5, rating: 8, full: true })),
        (
            "ScoreMessage",
            GameMessage::Score(ScoreMessage {
                tonight: vec![Standing { name: "Anna".into(), color: "blue".into(), mark: MicMark::Plain, score: 5000 }],
                next: Some(NextSong { title: "Next".into(), artist: "Band".into(), singers: vec!["Anna".into()] }),
                at_core_sec: 900.0,
                rows: vec![ScoreRow {
                    player: anna(),
                    difficulty: Difficulty::Easy,
                    score: 5000,
                    possible_score: 6000,
                    notes_hit_percent: Some(86),
                    golden_hit: 6,
                    golden_total: 7,
                    best_line: Some(14),
                    best_line_rating: Some(8),
                    rating: Some(7),
                    voice: None,
                    voice_name: None,
                    place: 1,
                    points: vec![0, 5000],
                }],
                graph: ScoreGraph { start_sec: 0.0, end_sec: 180.0, at_sec: vec![0.0, 180.0], skipped: vec![[20.0, 30.0]] },
                stopped_at_sec: None,
                skipped_notes: false,
                speed: 1.0,
                counts_as_play: true,
            }),
        ),
        (
            "SyncTestMessage",
            GameMessage::SyncTest(SyncTestMessage { running: true, first_click_core_sec: None, latency_ms: 80.0 }),
        ),
    ]
}

/// The members of an interface of `messages.ts`, without those it extends.
fn members(interface: &str) -> BTreeSet<String> {
    let start = VIEW_TYPES.find(&format!("export interface {interface} ")).unwrap_or_else(|| panic!("{interface}"));
    let body = &VIEW_TYPES[start..];
    let body = &body[..body.find("\n}").unwrap()];
    let mut members: BTreeSet<String> = body
        .lines()
        .filter_map(|line| line.strip_prefix("  readonly "))
        .map(|line| line.split(':').next().unwrap().trim_end_matches('?').to_owned())
        .collect();
    if body.lines().next().unwrap().contains("extends ScreenPlayer") {
        members.extend(self::members("ScreenPlayer"));
    }

    members
}

fn keys(value: &Value) -> BTreeSet<String> {
    value.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn every_message_has_the_fields_the_view_knows() {
    for (interface, message) in one_of_each() {
        assert_eq!(members(interface), keys(&serde_json::to_value(&message).unwrap()), "{interface}");
    }

    let json = |i: usize| serde_json::to_value(&one_of_each()[i].1).unwrap();
    assert_eq!(members("ScreenPlayer"), keys(&json(1)["players"][0]));
    assert_eq!(members("LaneInfo"), keys(&json(2)["lanes"][0]));
    assert_eq!(members("Standing"), keys(&json(7)["tonight"][0]));
    assert_eq!(members("NextSong"), keys(&json(7)["next"]));
    assert_eq!(members("ScoreRow"), keys(&json(7)["rows"][0]));
    assert_eq!(members("ScoreGraph"), keys(&json(7)["graph"]));
    assert_eq!(members("SongbookCode"), keys(&json(1)["songbook"]));
}

#[test]
fn every_message_of_the_view_is_one_of_ours() {
    let theirs: BTreeSet<&str> =
        VIEW_TYPES.lines().filter_map(|line| line.strip_prefix("  readonly type: '")?.strip_suffix("';")).collect();

    let ours: Vec<Value> = one_of_each().iter().map(|(_, m)| serde_json::to_value(m).unwrap()["type"].clone()).collect();
    assert_eq!(theirs, ours.iter().map(|t| t.as_str().unwrap()).collect());
}

#[test]
fn a_tick_is_flat_numbers() {
    let tick = serde_json::to_value(&one_of_each()[5].1).unwrap();

    assert_eq!(json!([0, 395, 1, 7.0, 1, -2, 0, 4.25]), tick["beats"]);
    assert_eq!(json!([4120]), tick["scores"]);
}

#[test]
fn what_is_missing_is_null() {
    let json = |i: usize| serde_json::to_value(&one_of_each()[i].1).unwrap();

    assert_eq!(Value::Null, json(7)["stoppedAtSec"]);
    assert_eq!(Value::Null, json(8)["firstClickCoreSec"]);
}
