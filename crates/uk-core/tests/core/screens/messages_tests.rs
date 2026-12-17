//! Not from C#: the messages as the view reads them, compared with its own types.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use uk_core::game::{Difficulty, LyricsHiding};
use uk_core::history::ScoreTrend;
use uk_core::playback::PlaybackState;
use uk_core::players::{MicBinding, MicChannelSide, PlayerConfig};
use uk_core::screens::*;
use uk_core::songs::{LyricLine, Note, NoteTrack, NoteType};
use uk_core::timing::SongTimeline;

const VIEW_TYPES: &str = include_str!("../../../../../packages/game-view/src/messages.ts");

fn anna() -> ScreenPlayer {
    ScreenPlayer { player_id: 1, name: "Anna".into(), color: "blue".into() }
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
                number: 2,
                players: vec![anna()],
                songbook: Some(SongbookCode {
                    qr: vec![vec![true, false]],
                    url: "http://192.168.1.2:5055".into(),
                    pin: Some("1234".into()),
                }),
                window_hint: true,
                code_full_screen: false,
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
                lanes: vec![Lane { player: anna(), voice: 0, mic_delay_ms: 140.0 }],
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
                at_core_sec: 900.0,
                rows: vec![ScoreRow {
                    player: anna(),
                    difficulty: Difficulty::Easy,
                    score: 5000,
                    possible_score: 6000,
                    place: 1,
                    trend: Some(ScoreTrend { shares: vec![0.4, 0.6], ends_with_this_song: true }),
                }],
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
        .map(|line| line.split(':').next().unwrap().to_owned())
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
    assert_eq!(members("ScoreRow"), keys(&json(7)["rows"][0]));
    assert_eq!(members("ScoreTrend"), keys(&json(7)["rows"][0]["trend"]));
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

#[test]
fn only_players_with_a_microphone_are_on_a_display() {
    let mut players: Vec<PlayerConfig> = (1..=4).map(PlayerConfig::new).collect();
    for id in [0, 2, 3] {
        players[id].mic = Some(MicBinding::new("usb", MicChannelSide::Mono));
    }

    let shown = ScreenPlayer::on_display(&players, &[4, 2, 1]);

    assert_eq!(vec![(1, "blue"), (4, "yellow")], shown.iter().map(|p| (p.player_id, p.color.as_str())).collect::<Vec<_>>());
    assert_eq!("Player 1", shown[0].name);
}
