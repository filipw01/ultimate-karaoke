use crate::assert_close;
use uk_core::game::{Difficulty, GamePlayer, GameSession, NoNotes};
use uk_core::songs::{LyricLine, Note, NoteTrack, NoteType, Song};

/// BPM 120 (→ 480 beats/min, 125 ms/beat), GAP 1000 ms. One note per player track: beats 8–16.
fn song() -> Song {
    let track = |player, us_pitch, syllable| {
        NoteTrack::new(player, vec![LyricLine::new(8, vec![Note::new(NoteType::Normal, 8, 8, us_pitch, syllable)])])
    };
    Song {
        id: "s".into(),
        source_id: "s".into(),
        title: "t".into(),
        artist: "a".into(),
        bpm: 120.0,
        gap_ms: 1000.0,
        notes: Some(vec![track(0, 0, "la"), track(1, 7, "lo")]),
        ..Song::default()
    }
}

fn player(player_id: i32, track_index: i32, mic_delay_ms: f64) -> GamePlayer {
    GamePlayer { player_id, track_index, mic_delay_ms }
}

fn session(players: &[GamePlayer], difficulty: Difficulty) -> GameSession {
    GameSession::new(song(), players, difficulty).unwrap()
}

/// Game times in the middle of the note's beats 8..15.
fn note_times() -> impl Iterator<Item = f64> {
    (0..8).map(|i| 2.0 + f64::from(i) * 0.125 + 0.01)
}

#[test]
fn beat_at_uses_gap_and_quadrupled_bpm() {
    let s = session(&[player(1, 0, 0.0)], Difficulty::Medium);

    assert_close(0.0, s.beat_at(1.0), 6);
    assert_close(8.0, s.beat_at(2.0), 6); // 1 s after gap = 8 beats @ 125 ms
}

#[test]
fn sung_beat_at_subtracts_that_players_mic_delay() {
    // 250 ms mic delay = 2 beats at 125 ms/beat. The fill and the scorer both use this beat.
    let s = session(&[player(1, 0, 0.0), player(2, 1, 250.0)], Difficulty::Medium);

    assert_close(8.0, s.sung_beat_at(2.0, 1).unwrap(), 6);
    assert_close(6.0, s.sung_beat_at(2.0, 2).unwrap(), 6);
}

#[test]
fn sung_beat_at_slowed_down_the_mic_delay_covers_less_of_the_song() {
    // At half speed 250 ms of real time is 125 ms of the song = 1 beat, not 2.
    let mut s = session(&[player(1, 0, 250.0)], Difficulty::Medium);
    s.speed = 0.5;

    assert_close(7.0, s.sung_beat_at(2.0, 1).unwrap(), 6);
}

#[test]
fn tick_scores_each_player_on_its_own_track() {
    let mut s = session(&[player(1, 0, 0.0), player(2, 1, 0.0)], Difficulty::Hard);

    // P1 sings C (0), P2 sings G (7) — both correct.
    for t in note_times() {
        s.tick(t, |id| if id == 1 { 60.0 } else { 67.0 });
    }

    assert_eq!(8 * 100 + 1000, s.scorer(1).unwrap().score());
    assert_eq!(8 * 100 + 1000, s.scorer(2).unwrap().score());
}

#[test]
fn tick_mic_delay_shifts_evaluation_back_in_time() {
    // 125 ms delay = exactly one beat. Singing at game time 3.0 (beat 16, after the note)
    // is evaluated at beat 15 — the last beat of the note — and still counts.
    let mut delayed = session(&[player(1, 0, 125.0)], Difficulty::Hard);
    let mut plain = session(&[player(1, 0, 0.0)], Difficulty::Hard);

    assert_eq!(15, delayed.tick(3.01, |_| 60.0)[0].beat);
    assert_eq!(-1, plain.tick(3.01, |_| 60.0)[0].beat);
}

#[test]
fn standings_ordered_by_score() {
    let mut s = session(&[player(1, 0, 0.0), player(2, 1, 0.0)], Difficulty::Hard);
    for t in note_times() {
        s.tick(t, |id| if id == 2 { 67.0 } else { 65.0 }); // P1 wrong, P2 right
    }

    let standings = s.standings();
    assert_eq!(2, standings[0].player_id);
    assert!(standings[0].score > standings[1].score);
}

#[test]
fn track_index_beyond_range_falls_back_to_last_track() {
    let s = session(&[player(3, 5, 0.0)], Difficulty::Medium);

    assert_eq!("lo", s.track_of(3).unwrap().lines[0].notes[0].syllable);
    assert_eq!(16, s.last_beat());
}

/// Not in C# (it throws there): the notes are loaded on demand, so a song may come without.
#[test]
fn song_without_notes_is_refused() {
    let song = Song { notes: None, ..song() };
    assert_eq!(Some(NoNotes), GameSession::new(song, &[player(1, 0, 0.0)], Difficulty::Medium).err());
}

/// Not in C#: the score screen's share of what could have been scored when the song is stopped early.
#[test]
fn possible_score_at_counts_up_to_the_sung_beat() {
    let s = session(&[player(1, 0, 250.0)], Difficulty::Medium);

    assert_eq!(Some(200), s.possible_score_at(2.5, 1)); // beat 12, minus 2 beats of delay: 2 beats of the note
    assert_eq!(Some(1800), s.possible_score_at(60.0, 1));
    assert_eq!(None, s.possible_score_at(60.0, 2));
}
