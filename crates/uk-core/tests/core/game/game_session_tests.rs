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

/// On Hard.
fn player(player_id: i32, track_index: i32, mic_delay_ms: f64) -> GamePlayer {
    GamePlayer { player_id, track_index, mic_delay_ms, difficulty: Difficulty::Hard }
}

fn session(players: &[GamePlayer]) -> GameSession {
    GameSession::new(song(), players).unwrap()
}

/// Game times in the middle of the note's beats 8..15.
fn note_times() -> impl Iterator<Item = f64> {
    (0..8).map(|i| 2.0 + f64::from(i) * 0.125 + 0.01)
}

#[test]
fn beat_at_uses_gap_and_quadrupled_bpm() {
    let s = session(&[player(1, 0, 0.0)]);

    assert_close(0.0, s.beat_at(1.0), 6);
    assert_close(8.0, s.beat_at(2.0), 6); // 1 s after gap = 8 beats @ 125 ms
}

#[test]
fn sung_beat_at_subtracts_that_players_mic_delay() {
    // 250 ms mic delay = 2 beats at 125 ms/beat. The fill and the scorer both use this beat.
    let s = session(&[player(1, 0, 0.0), player(2, 1, 250.0)]);

    assert_close(8.0, s.sung_beat_at(2.0, 1).unwrap(), 6);
    assert_close(6.0, s.sung_beat_at(2.0, 2).unwrap(), 6);
}

#[test]
fn sung_beat_at_slowed_down_the_mic_delay_covers_less_of_the_song() {
    // At half speed 250 ms of real time is 125 ms of the song = 1 beat, not 2.
    let mut s = session(&[player(1, 0, 250.0)]);
    s.speed = 0.5;

    assert_close(7.0, s.sung_beat_at(2.0, 1).unwrap(), 6);
}

#[test]
fn tick_scores_each_player_on_its_own_track() {
    let mut s = session(&[player(1, 0, 0.0), player(2, 1, 0.0)]);

    // P1 sings C (0), P2 sings G (7) — both correct.
    for t in note_times() {
        s.tick(t, |id| if id == 1 { 60.0 } else { 67.0 });
    }

    assert_eq!(8 * 100 + 1000, s.scorer(1).unwrap().score());
    assert_eq!(8 * 100 + 1000, s.scorer(2).unwrap().score());
}

/// Two singers on the same voice, both a semitone sharp: within Easy's ±2, outside Hard's exact semitone.
#[test]
fn tick_judges_each_player_with_their_own_difficulty() {
    let mut s = session(&[GamePlayer { difficulty: Difficulty::Easy, ..player(1, 0, 0.0) }, player(2, 0, 0.0)]);

    for t in note_times() {
        s.tick(t, |_| 61.0);
    }

    assert_eq!(8 * 100 + 1000, s.scorer(1).unwrap().score());
    assert_eq!(0, s.scorer(2).unwrap().score());
    assert_eq!(Some(Difficulty::Easy), s.difficulty_of(1));
    assert_eq!(Some(Difficulty::Hard), s.difficulty_of(2));
}

#[test]
fn tick_mic_delay_shifts_evaluation_back_in_time() {
    // 125 ms delay = exactly one beat. Singing at game time 3.0 (beat 16, after the note)
    // is evaluated at beat 15 — the last beat of the note — and still counts.
    let mut delayed = session(&[player(1, 0, 125.0)]);
    let mut plain = session(&[player(1, 0, 0.0)]);

    assert_eq!(15, delayed.tick(3.01, |_| 60.0)[0].beat);
    assert_eq!(-1, plain.tick(3.01, |_| 60.0)[0].beat);
}

#[test]
fn standings_ordered_by_score() {
    let mut s = session(&[player(1, 0, 0.0), player(2, 1, 0.0)]);
    for t in note_times() {
        s.tick(t, |id| if id == 2 { 67.0 } else { 65.0 }); // P1 wrong, P2 right
    }

    let standings = s.standings();
    assert_eq!(2, standings[0].player_id);
    assert!(standings[0].score > standings[1].score);
}

#[test]
fn track_index_beyond_range_falls_back_to_last_track() {
    let s = session(&[player(3, 5, 0.0)]);

    assert_eq!("lo", s.track_of(3).unwrap().lines[0].notes[0].syllable);
    assert_eq!(16, s.last_beat());
}

/// Not in C# (it throws there): the notes are loaded on demand, so a song may come without.
#[test]
fn song_without_notes_is_refused() {
    let song = Song { notes: None, ..song() };
    assert_eq!(Some(NoNotes), GameSession::new(song, &[player(1, 0, 0.0)]).err());
}

/// Not in C#: the score screen's share of what could have been scored when the song is stopped early.
#[test]
fn possible_score_at_counts_up_to_the_sung_beat() {
    let s = session(&[player(1, 0, 250.0)]);

    assert_eq!(Some(200), s.possible_score_at(2.5, 1)); // beat 12, minus 2 beats of delay: 2 beats of the note
    assert_eq!(Some(1800), s.possible_score_at(60.0, 1));
    assert_eq!(None, s.possible_score_at(60.0, 2));
}

// ── Skipping ahead ──

/// Jump at 2.5 s (beat 12) to 2.875 s (beat 15). Player 1 (no delay) was scored up to beat 12, player 2 (250 ms = 2
/// beats) only up to beat 10: their beats 12–14 and 10–14 are out of reach, both phrases cut.
#[test]
fn skip_each_player_loses_from_their_sung_beat_to_the_target() {
    let mut s = session(&[player(1, 0, 0.0), player(2, 1, 250.0)]);

    s.skip(2.5, 2.875);

    assert_eq!(5 * 100, s.scorer(1).unwrap().max_score()); // beats 8–11 and 15
    assert_eq!(3 * 100, s.scorer(2).unwrap().max_score()); // beats 8, 9 and 15
    assert!(s.has_skipped_notes());
}

#[test]
fn skip_the_intro_changes_nothing() {
    let mut s = session(&[player(1, 0, 140.0)]);

    s.skip(0.2, 1.5); // beat −6.4 → 4: before the first note

    assert_eq!(8 * 100 + 1000, s.scorer(1).unwrap().max_score());
    assert!(!s.has_skipped_notes());
}

fn with_lines(gap_ms: f64, voices: &[&[(i32, i32)]]) -> Song {
    let line = |&(beat, us_pitch): &(i32, i32)| LyricLine::new(beat, vec![Note::new(NoteType::Normal, beat, 8, us_pitch, "la")]);
    let voices = (0..).zip(voices).map(|(voice, lines)| NoteTrack::new(voice, lines.iter().map(line).collect()));
    Song { gap_ms, notes: Some(voices.collect()), ..song() }
}

/// A singer who hits every note they hear, with a 250 ms mic delay (2 beats). Line A: C at beats 8–16 (2–3 s). Line B: G
/// at beats 40–48 (6–7 s). The DJ jumps from the middle of line A (2.5 s) into the middle of line B (6.5 s): for 250 ms
/// the mic still delivers line A's C while the scorer is at line B's G. None of that may count, nor the notes jumped
/// over — 100 %.
#[test]
fn skip_perfect_singer_across_a_jump_gets_full_marks() {
    const FRAME_SEC: f64 = 1.0 / 60.0;
    const DELAY_SEC: f64 = 0.25;
    const JUMP_AT_SEC: f64 = 2.5;
    const JUMP_TO_SEC: f64 = 6.5;
    let song = with_lines(1000.0, &[&[(8, 0), (40, 7)]]);
    let notes: Vec<Note> = song.notes.as_ref().unwrap()[0].all_notes().cloned().collect();
    let mut s = GameSession::new(song, &[player(1, 0, DELAY_SEC * 1000.0)]).unwrap();
    let clock = s.clone();
    let midi_at = |position_sec: f64| {
        let beat = clock.beat_at(position_sec);
        let note = notes.iter().find(|n| beat >= f64::from(n.start_beat) && beat < f64::from(n.end_beat()));
        note.map_or(-1.0, |n| f64::from(60 + n.us_pitch))
    };

    for t in (0..).map(|i| f64::from(i) * FRAME_SEC).take_while(|&t| t < JUMP_AT_SEC) {
        s.tick(t, |_| midi_at(t - DELAY_SEC));
    }
    s.skip(JUMP_AT_SEC, JUMP_TO_SEC);
    for since in (0..60).map(|i| f64::from(i) * FRAME_SEC) {
        // What the singer sang 250 ms ago: the old place until then, the new one after.
        let sung_since = since - DELAY_SEC;
        let sung_at = if sung_since < 0.0 { JUMP_AT_SEC + sung_since } else { JUMP_TO_SEC + sung_since };
        s.tick(JUMP_TO_SEC + since, |_| midi_at(sung_at));
    }

    let p = s.scorer(1).unwrap();
    assert_eq!(2 * 100 + 4 * 100, p.max_score()); // line A beats 8, 9; line B beats 44–47; both cut, no bonus
    assert_eq!(p.max_score(), p.score());
    assert_eq!(Some(p.max_score()), s.possible_score_at(JUMP_TO_SEC + 1.0, 1));
}

/// Line 1 at 20–21 s (beats 0–8), line 2 at 45–46 s (beats 200–208), line 3 at 47–48 s (beats 216–224).
fn long_intro() -> Song {
    with_lines(20_000.0, &[&[(0, 0), (200, 0), (216, 0)]])
}

#[test]
fn lyrics_skip_target_just_before_the_next_line_when_that_saves_time() {
    let s = GameSession::new(long_intro(), &[player(1, 0, 0.0)]).unwrap();

    assert_eq!(Some(17.0), s.lyrics_skip_target(5.0)); // in the intro: 3 s before the first line
    assert_eq!(None, s.lyrics_skip_target(15.0)); // that would save only 2 s
    assert_eq!(None, s.lyrics_skip_target(20.5)); // line 1 is being sung
    assert_eq!(Some(42.0), s.lyrics_skip_target(21.1)); // the break after line 1: 3 s before line 2
    assert_eq!(None, s.lyrics_skip_target(46.2)); // line 3 is less than a second away
    assert_eq!(None, s.lyrics_skip_target(50.0)); // after the last line there is nothing to skip to
}

/// At 21.1 s line 1 is over for the audience, but a 250 ms mic delay (2 beats) has not delivered its end: skipping now
/// would cut it. A moment later it may.
#[test]
fn lyrics_skip_target_waits_for_the_mic_to_deliver_the_last_note() {
    let s = GameSession::new(long_intro(), &[player(1, 0, 250.0)]).unwrap();

    assert_eq!(None, s.lyrics_skip_target(21.1));
    assert_eq!(Some(42.0), s.lyrics_skip_target(21.3));
}

/// Voice 1 sings at beats 0–8 and 200–208 (20–21 s, 45–46 s), voice 2 at beats 100–108 (32.5–33.5 s).
#[test]
fn lyrics_skip_target_duet_looks_at_every_voice_sung() {
    let session =
        |players: &[GamePlayer]| GameSession::new(with_lines(20_000.0, &[&[(0, 0), (200, 0)], &[(100, 7)]]), players).unwrap();
    let both = session(&[player(1, 0, 0.0), player(2, 1, 0.0)]);

    assert_eq!(Some(29.5), both.lyrics_skip_target(22.0)); // voice 2's line comes first
    assert_eq!(None, both.lyrics_skip_target(33.0)); // voice 2 is singing
    assert_eq!(Some(42.0), session(&[player(1, 0, 0.0)]).lyrics_skip_target(22.0)); // only voice 1 is sung: its next line
    assert_eq!(Some(29.5), session(&[]).lyrics_skip_target(22.0)); // no singers: the lyrics of every voice
}

/// Not in C#: a jump over an intro leaves the song sung through, one over notes does not, also those nobody sings here.
#[test]
fn skipped_notes_are_those_of_any_voice() {
    let mut s = GameSession::new(with_lines(20_000.0, &[&[(0, 0)], &[(100, 7)]]), &[player(1, 0, 0.0)]).unwrap();

    s.skip(5.0, 17.0);
    assert_eq!((12.0, false), (s.skipped_sec(), s.skipped_notes()));
    s.skip(25.0, 40.0);
    assert_eq!((27.0, true, false), (s.skipped_sec(), s.skipped_notes(), s.has_skipped_notes()));
}
