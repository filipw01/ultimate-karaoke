use chrono::{DateTime, TimeDelta, Utc};

use super::singer;
use crate::assert_close;
use uk_core::game::{Difficulty, GamePlayer, GameSession};
use uk_core::history::{Performance, SingerResult, SingingSession};
use uk_core::playback::{PlaybackState, sung_through};
use uk_core::players::PlayerConfig;
use uk_core::songs::{LyricLine, Note, NoteTrack, NoteType, Song};
use uk_core::timing::SongTimeline;

const TIMELINE: SongTimeline = SongTimeline { start_sec: 0.0, end_sec: 10.0 };

fn at() -> DateTime<Utc> {
    "2026-12-09T20:15:00Z".parse().unwrap()
}

fn line(beat: i32, us_pitch: i32, syllable: &str) -> LyricLine {
    LyricLine::new(beat, vec![Note::new(NoteType::Normal, beat, 8, us_pitch, syllable)])
}

/// BPM 120 (125 ms per beat), GAP 1000 ms: one note per voice on beats 8–16 = game time 2–3 s.
fn song() -> Song {
    Song {
        id: "local::a/b.txt".into(),
        source_id: "local".into(),
        title: "Fire Lake".into(),
        artist: "Bob Seger".into(),
        bpm: 120.0,
        gap_ms: 1000.0,
        notes: Some(vec![NoteTrack::new(0, vec![line(8, 0, "la")]), NoteTrack::new(1, vec![line(8, 7, "lo")])]),
        ..Song::default()
    }
}

fn player(player_id: i32, track_index: i32, difficulty: Difficulty) -> GamePlayer {
    GamePlayer { player_id, track_index, mic_delay_ms: 0.0, difficulty }
}

fn game(song: Song, players: &[GamePlayer]) -> GameSession {
    GameSession::new(song, players).unwrap()
}

fn sing(game: &mut GameSession, until_sec: f64, midi_of: impl Fn(i32) -> f64) {
    let mut t = 2.0;
    while t < until_sec {
        game.tick(t + 0.01, &midi_of);
        t += 0.125;
    }
}

fn sung_duet() -> GameSession {
    let mut game = game(song(), &[player(2, 1, Difficulty::Hard), player(1, 0, Difficulty::Hard)]);
    game.speed = 0.8;
    sing(&mut game, 3.0, |id| if id == 1 { 60.0 } else { 66.0 }); // P1 right, P2 a semitone off
    game
}

fn of(game: &GameSession, timeline: &SongTimeline, position_sec: f64, sung_through: bool) -> Performance {
    Performance::of(game, timeline, position_sec, sung_through, at(), None, |_| (None, None))
}

fn sung(sung_sec: f64, length_sec: f64, finished: bool, singers: &[SingerResult]) -> Performance {
    Performance { singers: singers.to_vec(), finished, ..super::performance("t", at(), sung_sec, length_sec) }
}

#[test]
fn of_sung_through_keeps_what_the_score_screen_shows() {
    let who_of = |id| if id == 1 { (Some("  Anna  ".to_owned()), None) } else { (None, Some("Red, taped".to_owned())) };
    let p = Performance::of(&sung_duet(), &TIMELINE, 5.0, true, at(), Some(7), who_of);

    assert_eq!(("local::a/b.txt", "Bob Seger", "Fire Lake"), (p.song_id.as_str(), p.artist.as_str(), p.title.as_str()));
    assert_eq!((at(), Some(7), true), (p.started_at_utc, p.session_id, p.finished));
    assert_eq!((5.0, 10.0, Some(Difficulty::Hard), 0.8), (p.sung_sec, p.length_sec, p.difficulty, p.speed));
    let hard = |voice, singer| SingerResult { voice, difficulty: Some(Difficulty::Hard), sang: Some(true), ..singer };
    let anna = singer(1, Some("Anna"), 1800, 1800);
    let second = SingerResult { mic_name: Some("Red, taped".into()), ..singer(2, None, 0, 1800) };
    assert_eq!(
        vec![hard(0, SingerResult { max_score: 1800, ..anna }), hard(1, SingerResult { max_score: 1800, ..second })],
        p.singers
    );
}

#[test]
fn of_who_missed_everything_sang_whose_mic_stayed_silent_did_not() {
    let mut game = game(song(), &[player(1, 0, Difficulty::Hard), player(2, 0, Difficulty::Hard)]);
    sing(&mut game, 3.0, |id| if id == 1 { 66.0 } else { -1.0 });

    let p = of(&game, &TIMELINE, 5.0, true);

    assert_eq!(vec![0, 0], p.singers.iter().map(|s| s.score).collect::<Vec<_>>());
    assert_eq!(vec![(1, Some(0.0))], p.counted_singers().map(|s| (s.player_id, s.share())).collect::<Vec<_>>());
}

#[test]
fn of_singers_on_different_levels_each_keeps_theirs_no_shared_level() {
    let game = game(song(), &[player(1, 0, Difficulty::Easy), player(2, 1, Difficulty::Hard)]);

    let p = of(&game, &TIMELINE, 5.0, true);

    let levels: Vec<_> = p.singers.iter().map(|s| s.difficulty).collect();
    assert_eq!(vec![Some(Difficulty::Easy), Some(Difficulty::Hard)], levels);
    assert_eq!(None, p.difficulty);
}

#[test]
fn of_stopped_early_possible_is_what_could_be_scored_until_then() {
    let mut game = game(song(), &[player(1, 0, Difficulty::Hard)]);
    sing(&mut game, 2.5, |_| 60.0);

    let p = of(&game, &TIMELINE, 2.5, false);

    let [s] = &p.singers[..] else { panic!("one singer") };
    assert_eq!((400, 1800, 400, Some(1.0)), (s.score, s.max_score, s.possible_score, s.share()));
    assert_eq!((false, 2.5, None), (p.finished, p.sung_sec, p.session_id));
}

#[test]
fn of_audio_ends_before_the_last_notes_sung_through_by_the_shared_rule() {
    // The audio ends at 2.5 s, half way into the last note (2–3 s): its last beats were never judged, yet the song ended
    // by itself: sung through for the score history exactly as for the phones' rating round.
    let game = game(song(), &[player(1, 0, Difficulty::Easy)]);
    let sung_through = sung_through(PlaybackState::Playing, true, 2.5, 3.0, false);

    let p = of(&game, &SongTimeline { start_sec: 0.0, end_sec: 2.5 }, 2.5, sung_through);

    assert!(sung_through && p.finished && p.counts_as_play());
    assert!(p.singers[0].possible_score < p.singers[0].max_score);
}

#[test]
fn of_skipped_to_the_end_not_a_full_play_not_a_best_score() {
    // One singer hits the first note, then the DJ jumps from 3 s to the end of a 10 s song: 7 s were never sung.
    let notes = Some(vec![NoteTrack::new(0, vec![line(8, 0, "la"), line(40, 0, "lo")])]); // the second at 6–7 s
    let mut game = game(Song { notes, ..song() }, &[player(1, 0, Difficulty::Easy)]);
    sing(&mut game, 3.0, |_| 60.0);
    game.skip(3.0, 10.0);
    let sung_through = sung_through(PlaybackState::Playing, true, 10.0, 7.0, game.skipped_notes());

    let p = of(&game, &TIMELINE, 10.0, sung_through);

    assert!(game.skipped_notes());
    assert!(!p.finished);
    assert_close(3.0, p.sung_sec, 3);
    assert!(!p.counts_as_play());
    assert_eq!(0, p.counted_singers().count()); // 100 % of the 3 s sung, but never a best score
}

#[test]
fn of_skipped_intro_only_still_sung_through_time_counts_without_it() {
    let mut game = game(song(), &[player(1, 0, Difficulty::Easy)]);
    game.skip(0.0, 1.5); // before the note at 2–3 s
    let sung_through = sung_through(PlaybackState::Playing, true, 10.0, 3.0, game.skipped_notes());

    let p = of(&game, &TIMELINE, 10.0, sung_through);

    assert!(!game.skipped_notes());
    assert!(p.finished && p.counts_as_play());
    assert_close(8.5, p.sung_sec, 3);
}

#[test]
fn counts_as_play_half_way_or_sung_through() {
    for (sung_sec, finished, counts) in [(50.0, false, true), (49.9, false, false), (10.0, true, true)] {
        assert_eq!(counts, sung(sung_sec, 100.0, finished, &[]).counts_as_play(), "{sung_sec}");
    }
}

#[test]
fn counted_singers_only_from_plays_and_only_who_could_score() {
    let anna = singer(1, Some("Anna"), 500, 1000);
    let silent_voice = SingerResult { voice: 1, ..singer(2, Some("Ben"), 0, 0) };

    let play = sung(60.0, 100.0, false, &[anna.clone(), silent_voice]);
    assert_eq!(vec![&anna], play.counted_singers().collect::<Vec<_>>());
    assert_eq!(0, sung(20.0, 100.0, false, &[anna]).counted_singers().count());
}

#[test]
fn share_is_the_score_of_what_was_possible() {
    assert_eq!(Some(0.25), singer(1, None, 250, 1000).share());
    assert_eq!(Some(1.0), singer(1, None, 1200, 1000).share());
    assert_eq!(None, singer(1, None, 0, 0).share());
}

#[test]
fn person_key_the_name_without_case_an_unnamed_slot_is_its_own_person() {
    let key = |player_id, name| singer(player_id, name, 0, 1).person_key();

    assert_eq!(key(1, Some("anna")), key(3, Some("Anna")));
    assert_ne!(key(1, None), key(2, None));
    assert_ne!(key(1, None), key(1, Some("Player 1")));
    assert_eq!("Microphone 2", singer(2, None, 0, 1).display_name());
}

/// Not from C#: somebody who gave no name sang as the microphone (D22), also in the history.
#[test]
fn an_unnamed_singer_is_shown_as_the_microphone() {
    let red = SingerResult { mic_name: Some("Red, taped".into()), ..singer(2, None, 0, 1) };

    assert_eq!("Red, taped", red.display_name());
    assert_eq!("Anna", SingerResult { name: Some("Anna".into()), ..red.clone() }.display_name());
    assert_eq!(singer(2, None, 0, 1).person_key(), red.person_key(), "the slot, whatever the microphone is called");
}

#[test]
fn clean_name_trims_and_caps() {
    for (typed, kept) in [
        ("  Anna   Maria ", Some("Anna Maria")),
        ("   ", None),
        ("", None),
        ("Abcdefghijklmnopqrstuvw xyz", Some("Abcdefghijklmnopqrstuvw")),
    ] {
        assert_eq!(kept, PlayerConfig::clean_name(typed).as_deref());
    }
}

/// C#'s `Session_WithoutName_ShowsItsDay`: here the interface writes the day.
#[test]
fn session_has_a_clean_name_or_none_and_is_open_until_it_ended() {
    let session = |ended_at_utc| SingingSession { id: 1, name: None, started_at_utc: at(), ended_at_utc };

    assert_eq!(Some("Anna's birthday"), SingingSession::clean_name(" Anna's  birthday ").as_deref());
    assert_eq!(None, SingingSession::clean_name(""));
    assert_eq!(Some(40), SingingSession::clean_name(&"x".repeat(50)).map(|name| name.len()));
    assert!(session(None).is_open());
    assert!(!session(Some(at() + TimeDelta::hours(3))).is_open());
}
