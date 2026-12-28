//! What the game view is told and when: the contract in `packages/README.md`.

use chrono::DateTime;

use crate::assert_close;
use uk_core::game::{Difficulty, LyricsHiding, NoNotes, duet_voices::BOTH_VOICES};
use uk_core::history::Performance;
use uk_core::playback::PlaybackState;
use uk_core::players::{MicMark, PlayerConfig};
use uk_core::screens::*;
use uk_core::songs::{LyricLine, Note, NoteTrack, NoteType, Song};

/// 125 ms.
const BEAT_SEC: f64 = 0.125;
const C4: f64 = 60.0;
const SILENCE: f64 = -1.0;

fn note(start_beat: i32, length_beats: i32) -> Note {
    Note::new(NoteType::Normal, start_beat, length_beats, 0, "la")
}

/// BPM 120 (a beat every 125 ms) from the start of the audio. Phrases of eight beats at 8, 24 and 40; it ends at 8 s.
fn solo() -> Song {
    let lines = [8, 24, 40].map(|beat| LyricLine::new(beat, vec![note(beat, 8)]));
    Song {
        id: "s".into(),
        title: "Title".into(),
        artist: "Artist".into(),
        bpm: 120.0,
        notes: Some(vec![NoteTrack::new(0, lines.to_vec())]),
        end_ms: Some(8000.0),
        ..Song::default()
    }
}

fn duet() -> Song {
    let voice = |player, beat| NoteTrack::new(player, vec![LyricLine::new(beat, vec![note(beat, 8)])]);
    Song { notes: Some(vec![voice(0, 8), voice(1, 24)]), ..solo() }
}

fn player(player_id: i32) -> ScreenPlayer {
    ScreenPlayer {
        player_id,
        name: format!("P{player_id}"),
        mic_name: format!("Microphone {player_id}"),
        color: "blue".into(),
        mark: MicMark::Plain,
        phone: false,
        singer_name: Some(format!("P{player_id}")),
        given_mic_name: None,
    }
}

fn singer(player_id: i32, voice: i32) -> RoundSinger {
    RoundSinger { player: player(player_id), voice, mic_delay_ms: 0.0, difficulty: Difficulty::Medium }
}

/// The app, with a clock the test moves.
struct Party {
    screens: GameScreens,
    core_sec: f64,
    clock_sec: f64,
    latency_ms: f64,
    /// MIDI note per player, 1 first.
    sung: [f64; 8],
    steps: Vec<NextStep>,
}

impl Party {
    fn new() -> Self {
        Self {
            screens: GameScreens::new(ScreenSettings::default()),
            core_sec: 100.0,
            clock_sec: 0.0,
            latency_ms: 0.0,
            sung: [SILENCE; 8],
            steps: Vec::new(),
        }
    }

    /// A song is loaded, and everyone with a microphone sings.
    fn loaded(song: Song, singers: Vec<RoundSinger>) -> Self {
        let mut party = Self::new();
        party.screens.set_players(singers.iter().map(|s| s.player.clone()).collect());
        party.screens.set_singers(singers);
        assert_eq!(Ok(true), party.screens.load(song, None));
        party.told();
        party
    }

    /// As [`loaded`](Self::loaded), and the round has begun.
    fn playing(song: Song, singers: Vec<RoundSinger>) -> Self {
        let mut party = Self::loaded(song, singers);
        party.begin();
        party.told();
        party
    }

    fn begin(&mut self) {
        assert!(self.screens.play(self.core_sec));
        self.core_sec += 3.0;
        assert_eq!(Some(NextStep::StartSong), self.screens.advance(self.reading(), &[]));
        self.clock_sec = 0.0;
        assert!(self.screens.start(self.reading(), None));
    }

    fn reading(&self) -> ClockReading {
        ClockReading { at_core_sec: self.core_sec, clock_sec: self.clock_sec, running: true, output_latency_ms: self.latency_ms }
    }

    fn pass(&mut self) -> Option<NextStep> {
        let mics: Vec<MicReading> =
            (1..).zip(self.sung).map(|(player_id, midi_note)| MicReading { player_id, midi_note, level: 0.5 }).collect();
        self.screens.advance(self.reading(), &mics)
    }

    /// The clock runs to `clock_sec`, with a pass every 16 ms.
    fn sing_until(&mut self, clock_sec: f64) {
        while self.clock_sec < clock_sec {
            self.core_sec += 0.016;
            self.clock_sec += 0.016 * self.screens.speed();
            let step = self.pass();
            self.steps.extend(step);
        }
    }

    /// What was sent since the last call.
    fn told(&mut self) -> Vec<GameMessage> {
        self.screens.take_messages()
    }
}

fn kinds(messages: &[GameMessage]) -> Vec<String> {
    messages.iter().map(|m| serde_json::to_value(m).unwrap()["type"].as_str().unwrap().to_owned()).collect()
}

macro_rules! only {
    ($messages:expr, $kind:ident) => {
        $messages.iter().filter_map(|m| if let GameMessage::$kind(m) = m { Some(m.clone()) } else { None }).collect::<Vec<_>>()
    };
}

fn beats(ticks: &[TickMessage]) -> Vec<i32> {
    let mut beats: Vec<i32> = ticks.iter().flat_map(|t| &t.beats).map(|b| b.beat).collect();
    beats.dedup();
    beats
}

// ── The 3-2-1 ───────────────────────────────────────────────────────────

#[test]
fn counts_three_two_one_and_then_asks_for_the_song_once() {
    let mut party = Party::loaded(solo(), vec![singer(1, 0)]);

    assert!(party.screens.play(100.0));
    for (core_sec, shown) in [(100.5, 3), (101.0, 2), (101.5, 2), (102.0, 1), (102.9, 1)] {
        party.core_sec = core_sec;
        assert_eq!((None, shown), (party.pass(), party.screens.countdown()));
    }

    party.core_sec = 103.0;
    assert_eq!(Some(NextStep::StartSong), party.pass());
    assert_eq!(None, party.pass());

    let stages = only!(party.told(), Stage);
    assert_eq!(vec![3, 2, 1], stages.iter().map(|s| s.countdown).collect::<Vec<_>>());
    assert!(stages.iter().all(|s| s.state == PlaybackState::Countdown));
}

#[test]
fn a_round_begins_with_song_stage_and_tick() {
    let mut party = Party::loaded(solo(), vec![singer(1, 0)]);
    assert!(party.screens.play(party.core_sec));
    party.core_sec += 3.0;
    party.pass();
    party.told();

    assert!(party.screens.start(party.reading(), Some(6.0)));

    assert_eq!(0, party.screens.countdown());
    let told = party.told();
    assert_eq!(vec!["song", "stage", "tick"], kinds(&told));
    let stage = only!(told, Stage).remove(0);
    assert_eq!((PlaybackState::Playing, 0), (stage.state, stage.countdown));
    assert_eq!(6.0, only!(told, Song)[0].timeline.unwrap().end_sec);
    assert!(only!(told, Tick)[0].beats.is_empty());
}

#[test]
fn a_countdown_called_off_shows_no_scores() {
    let mut party = Party::loaded(solo(), vec![singer(1, 0)]);
    party.screens.play(party.core_sec);
    party.told();

    assert!(party.screens.cancel_countdown());
    party.core_sec += 5.0;

    assert_eq!(None, party.pass());
    let told = party.told();
    assert_eq!(vec!["stage"], kinds(&told));
    assert_eq!(PlaybackState::Loaded, only!(told, Stage)[0].state);
    assert!(!party.screens.start(party.reading(), None));
}

#[test]
fn a_song_without_notes_is_not_loaded() {
    let mut screens = GameScreens::default();

    assert_eq!(Err(NoNotes), screens.load(Song { notes: None, ..solo() }, None));
    assert_eq!(Err(NoNotes), screens.load(Song { notes: Some(Vec::new()), ..solo() }, None));
    assert_eq!(PlaybackState::Idle, screens.state());
}

// ── Ticks ───────────────────────────────────────────────────────────────

#[test]
fn every_judged_beat_is_told() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sung[0] = C4;

    party.sing_until(2.5);

    let ticks = only!(party.told(), Tick);
    assert_eq!((8..16).collect::<Vec<_>>(), beats(&ticks));
    assert!(ticks.iter().flat_map(|t| &t.beats).all(|b| b.correct && b.lane == 0 && b.row_pitch == 0.0));
    assert_eq!(8 * 100 + 1000, ticks.last().unwrap().scores[0]);
    assert_eq!(vec![0.5], ticks.last().unwrap().levels);
}

#[test]
fn no_beat_is_lost_when_the_core_scores_more_often_than_the_view_is_told() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sung[0] = C4;

    // A pass every 2 ms.
    for _ in 0..1100 {
        party.core_sec += 0.002;
        party.clock_sec += 0.002;
        party.pass();
    }

    let ticks = only!(party.told(), Tick);
    assert!((110..=147).contains(&ticks.len()), "{} ticks in 2.2 s", ticks.len());
    assert_eq!((8..16).collect::<Vec<_>>(), beats(&ticks));
}

#[test]
fn a_beat_comes_again_only_when_the_last_word_on_it_changed() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.clock_sec = 8.1 * BEAT_SEC;
    party.sung[0] = C4 + 6.0;
    party.sing_until(8.4 * BEAT_SEC);
    party.sung[0] = C4;
    party.sing_until(8.9 * BEAT_SEC);

    let told: Vec<(i32, bool)> = only!(party.told(), Tick).iter().flat_map(|t| &t.beats).map(|b| (b.beat, b.correct)).collect();
    assert_eq!(vec![(8, false), (8, true)], told);
}

#[test]
fn silence_is_left_out() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);

    party.sing_until(3.0);

    let ticks = only!(party.told(), Tick);
    assert!(ticks.len() > 100 && beats(&ticks).is_empty());
}

#[test]
fn the_audience_hears_the_song_later_than_the_player_plays_it() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.latency_ms = 200.0;

    party.sing_until(1.0);

    let tick = only!(party.told(), Tick).pop().unwrap();
    assert_close(tick.clock_sec - 0.2, tick.display_sec, 9);
    assert_eq!(party.core_sec, tick.at_core_sec);
}

#[test]
fn a_tick_names_the_lanes_whose_phone_sends_nothing() {
    let mut party = Party::playing(solo(), vec![singer(1, 0), singer(2, 0)]);
    // A player who does not sing has no lane to say it in
    party.screens.set_silent(vec![2, 5]);
    party.sing_until(1.0);
    assert_eq!(only!(party.told(), Tick).pop().unwrap().silent, [1]);
}

#[test]
fn each_singer_is_judged_behind_their_own_microphone() {
    let late = RoundSinger { mic_delay_ms: 250.0, ..singer(2, 0) };
    let mut party = Party::playing(solo(), vec![singer(1, 0), late]);
    party.clock_sec = 9.5 * BEAT_SEC;
    party.sung = [C4; 8];
    party.pass();
    party.clock_sec = 11.5 * BEAT_SEC;
    party.core_sec += 1.0;
    party.pass();

    let told: Vec<(usize, i32)> = only!(party.told(), Tick).iter().flat_map(|t| &t.beats).map(|b| (b.lane, b.beat)).collect();
    assert_eq!(vec![(0, 9), (0, 11), (1, 9)], told);
}

#[test]
fn a_stream_that_fills_up_does_not_run() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);

    party.core_sec += 1.0;
    let stuck = ClockReading { running: false, ..party.reading() };
    party.screens.advance(stuck, &[]);

    assert!(!only!(party.told(), Tick)[0].running);
}

#[test]
fn pause_and_resume_send_one_tick_each() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sing_until(1.0);
    party.told();

    assert!(party.screens.pause(party.reading()));
    assert_eq!(None, party.pass());
    let told = party.told();
    assert_eq!(vec!["stage", "tick"], kinds(&told));
    assert!(!only!(told, Tick)[0].running);

    assert!(party.screens.resume(party.reading()));
    let told = party.told();
    assert_eq!(vec!["stage", "tick"], kinds(&told));
    assert!(only!(told, Tick)[0].running);
}

// ── Phrases ─────────────────────────────────────────────────────────────

#[test]
fn a_full_phrase_is_praised_when_its_last_beat_is_over() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sung[0] = C4;

    party.sing_until(1.97);
    assert!(only!(party.told(), Phrase).is_empty());
    party.sing_until(2.1);

    let phrase = only!(party.told(), Phrase).remove(0);
    assert_eq!((0, 8, true), (phrase.lane, phrase.rating, phrase.full));
    assert!((2.0..2.02).contains(&phrase.at_sec));
}

#[test]
fn a_phrase_is_rated_after_the_mic_delay() {
    let mut party = Party::playing(solo(), vec![RoundSinger { mic_delay_ms: 500.0, ..singer(1, 0) }]);
    party.sung[0] = C4;

    party.sing_until(2.49);
    assert!(only!(party.told(), Phrase).is_empty());
    party.sing_until(2.55);
    assert_eq!(1, only!(party.told(), Phrase).len());
}

#[test]
fn nobody_is_mocked() {
    // Five of eight beats: "good" in USDX, which we do not show. Six: "great".
    for (beats, rating) in [(5, None), (6, Some(6)), (7, Some(7))] {
        let mut party = Party::playing(solo(), vec![singer(1, 0)]);
        party.sung[0] = C4;
        party.sing_until(f64::from(8 + beats) * BEAT_SEC - 0.02);
        party.sung[0] = SILENCE;
        party.sing_until(2.1);

        let praised = only!(party.told(), Phrase);
        assert_eq!(rating, praised.first().map(|p| p.rating), "{beats} beats");
        assert!(praised.iter().all(|p| !p.full));
    }
}

#[test]
fn phrases_before_a_later_start_are_not_rated() {
    let mut party = Party::loaded(Song { start_sec: Some(3.5), ..solo() }, vec![singer(1, 0)]);
    party.begin();
    party.clock_sec = 3.5;
    party.sung[0] = C4;

    party.sing_until(4.5);

    let phrases = only!(party.told(), Phrase);
    assert!(phrases.iter().all(|p| p.at_sec > 4.0), "only the second phrase may be: {phrases:?}");
}

// ── The game view ───────────────────────────────────────────────────────

#[test]
fn a_view_that_comes_up_late_gets_everything_once_with_all_beats() {
    let mut party = Party::playing(solo(), vec![singer(1, 0), singer(2, 0)]);
    party.sung[..2].copy_from_slice(&[C4, C4 + 6.0]);
    party.sing_until(2.5);
    party.told();

    party.screens.tell_everything();

    let told = party.told();
    assert_eq!(vec!["settings", "display", "song", "lyrics", "stage", "tick"], kinds(&told));
    assert_eq!(vec![1, 2], only!(told, Song)[0].lanes.iter().map(|l| l.player.player_id).collect::<Vec<_>>());
    let of_lane = |lane| only!(told, Tick)[0].beats.iter().filter(|b| b.lane == lane).map(|b| (b.beat, b.correct)).collect();
    let sung = |correct| (8..16).map(|beat| (beat, correct)).collect::<Vec<_>>();
    assert_eq!((sung(true), sung(false)), (of_lane(0), of_lane(1)));

    party.sing_until(2.6);
    assert!(beats(&only!(party.told(), Tick)).is_empty());
}

#[test]
fn without_singers_there_are_lyrics_only() {
    let mut party = Party::loaded(solo(), Vec::new());
    party.screens.set_players(vec![player(2)]);
    party.begin();
    party.sung = [C4; 8];
    party.sing_until(2.1);

    let told = party.told();
    let song = only!(told, Song).pop().unwrap();
    assert_eq!((0, 1), (song.lanes.len(), song.voices.len()));
    assert!(only!(told, Tick).iter().all(|t| t.scores.is_empty() && t.beats.is_empty()));
    assert!(only!(told, Phrase).is_empty());
}

#[test]
fn a_running_song_keeps_its_lanes() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.screens.set_players(vec![player(1), player(2)]);
    party.screens.set_singers(vec![singer(1, 0), singer(2, 0)]);
    assert_eq!(vec!["display"], kinds(&party.told()));

    party.sing_until(0.1);
    assert_eq!(1, only!(party.told(), Tick)[0].scores.len());

    party.screens.stop(party.reading());
    party.begin();
    assert_eq!(2, only!(party.told(), Song).pop().unwrap().lanes.len());
}

#[test]
fn who_sings_is_told_before_the_song() {
    let mut party = Party::loaded(solo(), vec![singer(1, 0)]);
    party.told();

    party.screens.set_players(vec![player(1), player(2)]);
    party.screens.set_singers(vec![singer(1, 0), singer(2, 0)]);
    party.screens.set_singers(vec![singer(1, 0), singer(2, 0)]);

    let told = party.told();
    assert_eq!(vec!["display", "song", "song"], kinds(&told));
    assert_eq!(2, only!(told, Song)[1].lanes.len());
}

#[test]
fn a_single_singer_of_a_duet_gets_both_voices_as_one_more_track() {
    let mut party = Party::loaded(duet(), vec![singer(1, BOTH_VOICES)]);
    party.begin();

    let song = only!(party.told(), Song).remove(0);

    assert_eq!((3, 2), (song.voices.len(), song.lanes[0].voice));
    assert_eq!(vec![8, 24], song.voices[2].lines.iter().map(LyricLine::first_note_beat).collect::<Vec<_>>());
}

#[test]
fn duet_singers_point_to_their_voice() {
    let chart = Song { voice1: Some("Freddie Mercury".into()), voice2: Some("David Bowie, the lower voice".into()), ..duet() };
    let mut party = Party::loaded(chart, vec![singer(1, 1), singer(2, 0)]);
    party.begin();

    let song = only!(party.told(), Song).remove(0);

    assert_eq!(vec![(1, 1), (2, 0)], song.lanes.iter().map(|l| (l.player.player_id, l.voice)).collect::<Vec<_>>());
    assert_eq!(2, song.voices.len());
    assert_eq!(Some("David Bowie, the lower voice"), song.lanes[0].voice_name.as_deref());
    assert_eq!(Some("Freddie Mercury"), song.lanes[1].voice_name.as_deref());
}

#[test]
fn settings_video_and_songbook_are_told_when_they_change() {
    let mut party = Party::loaded(solo(), vec![singer(1, 0)]);
    for _ in 0..2 {
        party.screens.set_settings(ScreenSettings { reduce_effects: true, ..ScreenSettings::default() });
        party.screens.set_has_video(true);
        party.screens.set_songbook(SongbookCode::new("http://192.168.1.2:5055/", Some("1234".into())));
        party.screens.set_lyrics_hiding(LyricsHiding::LastWord);
        party.screens.set_sync_test(Some(SyncTest { first_click_core_sec: None, latency_ms: 80.0 }));
    }

    let told = party.told();
    assert_eq!(vec!["settings", "stage", "display", "lyrics", "syncTest"], kinds(&told));
    assert!(only!(told, Stage)[0].has_video);
    let display = only!(told, Display).pop().unwrap();
    assert_eq!(Some("1234"), display.songbook.unwrap().pin.as_deref());

    party.screens.set_sync_test(None);
    assert!(!only!(party.told(), SyncTest)[0].running);
}

/// Blind mode (D24) and the next song are in the song message, sent again once when they change.
#[test]
fn blind_mode_and_the_next_song_are_told_with_the_song() {
    let mut party = Party::loaded(solo(), vec![singer(1, 0)]);
    party.told();
    for _ in 0..2 {
        party.screens.set_hide_notes(true);
        party.screens.set_hide_points(true);
        party.screens.set_next_title(Some("Dancing Queen".into()));
    }

    let song = only!(party.told(), Song).pop().unwrap();
    assert_eq!((true, true, Some("Dancing Queen")), (song.hide_notes, song.hide_points, song.next_title.as_deref()));
    assert!(party.screens.hides_notes() && party.screens.hides_points());

    party.screens.set_next_title(None);
    assert_eq!(None, only!(party.told(), Song)[0].next_title);
}

#[test]
fn a_lane_shows_who_holds_the_microphone_else_the_microphone() {
    let mic = PlayerConfig { mic_name: Some("Red, taped".into()), mark: MicMark::Dotted, ..PlayerConfig::new(2) };

    let unnamed = ScreenPlayer::new(&mic);
    let held = ScreenPlayer::new(&PlayerConfig { singer_name: Some("Anna".into()), ..mic });

    assert_eq!(
        ("Red, taped", "Red, taped", "red", MicMark::Dotted),
        (&*unnamed.name, &*unnamed.mic_name, &*unnamed.color, unnamed.mark)
    );
    assert_eq!(("Anna", "Red, taped"), (&*held.name, &*held.mic_name));
}

// ── The end and the scores ──────────────────────────────────────────────

#[test]
fn at_its_end_the_song_stops_once() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sung[0] = C4;

    party.sing_until(8.2);
    assert_eq!(vec![NextStep::StopSong], party.steps);
    party.told();
    assert!(party.screens.stop(party.reading()));

    let told = party.told();
    assert_eq!(vec!["score", "stage"], kinds(&told));
    let score = only!(told, Score).remove(0);
    assert_eq!((None, 1.0, party.core_sec), (score.stopped_at_sec, score.speed, score.at_core_sec));
    let all = 3 * (800 + 1000);
    assert_eq!((all, all, 1), (score.rows[0].score, score.rows[0].possible_score, score.rows[0].place));
    assert_eq!(PlaybackState::Score, only!(told, Stage)[0].state);
}

#[test]
fn an_early_stop_says_when_and_what_was_possible_until_then() {
    let mut party = Party::playing(solo(), vec![singer(2, 0), singer(1, 0)]);
    party.sung = [SILENCE; 8];
    party.sung[1] = C4;
    party.sing_until(2.9);
    party.told();

    assert!(party.screens.stop(party.reading()));

    let score = only!(party.told(), Score).remove(0);
    assert_close(party.clock_sec, score.stopped_at_sec.unwrap(), 9);
    let rows: Vec<_> = score.rows.iter().map(|r| (r.player.player_id, r.score, r.possible_score, r.place)).collect();
    assert_eq!(vec![(1, 0, 1800, 0), (2, 1800, 1800, 1)], rows);
}

#[test]
fn the_rounds_timeline_stays_until_the_song_is_unloaded() {
    assert_eq!(None, Party::loaded(solo(), vec![singer(1, 0)]).screens.timeline());

    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    let told = party.screens.timeline();
    assert_eq!(8.0, told.unwrap().end_sec);

    party.screens.stop(party.reading());
    assert_eq!(told, party.screens.timeline());
    party.screens.unload();
    assert_eq!(None, party.screens.timeline());
}

#[test]
fn a_view_loaded_again_on_the_score_screen_gets_the_scores_again() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sing_until(1.0);
    party.told();
    party.screens.stop(party.reading());
    let scores = only!(party.told(), Score);

    party.screens.tell_everything();

    let told = party.told();
    assert_eq!(vec!["settings", "display", "song", "lyrics", "score", "stage"], kinds(&told));
    assert_eq!(scores, only!(told, Score));
    assert_eq!(PlaybackState::Score, only!(told, Stage)[0].state);

    assert!(party.screens.home());
    party.screens.tell_everything();
    assert!(only!(party.told(), Score).is_empty());
}

#[test]
fn sung_again_everything_starts_from_zero() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sung[0] = C4;
    party.sing_until(3.0);
    party.screens.stop(party.reading());
    party.told();

    party.begin();

    let tick = only!(party.told(), Tick).remove(0);
    assert_eq!((vec![0], 0), (tick.scores, tick.beats.len()));
}

#[test]
fn stopped_in_the_countdown_there_is_nothing_to_show() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.screens.stop(party.reading());
    party.screens.play(party.core_sec);
    party.told();

    assert!(party.screens.stop(party.reading()));

    assert!(only!(party.told(), Score)[0].rows.is_empty());
}

#[test]
fn unloading_empties_the_screens() {
    let mut party = Party::loaded(solo(), vec![singer(1, 0)]);
    party.screens.set_has_video(true);

    assert!(party.screens.unload());

    let stage = only!(party.told(), Stage).pop().unwrap();
    assert_eq!((PlaybackState::Idle, false), (stage.state, stage.has_video));
    party.screens.tell_everything();
    assert_eq!(vec!["settings", "display", "lyrics", "stage"], kinds(&party.told()));
}

// ── The songbook's code on the whole screen ─────────────────────────────

fn code() -> Option<SongbookCode> {
    SongbookCode::new("http://192.168.1.2:5055/", None)
}

/// The code fills the window.
fn with_code(mut party: Party) -> Party {
    party.screens.set_songbook(code());
    party.screens.set_code_full_screen(true);
    assert!(party.screens.code_full_screen());
    party
}

#[test]
fn the_code_goes_from_the_whole_screen_before_the_singing_starts() {
    let mut party = with_code(Party::loaded(solo(), vec![singer(1, 0)]));

    assert!(party.screens.code_full_screen());
    assert!(party.screens.play(party.core_sec));

    assert!(!party.screens.code_full_screen());
}

#[test]
fn the_code_goes_with_the_songbook_but_not_with_the_view() {
    let mut party = with_code(Party::loaded(solo(), vec![singer(1, 0)]));
    party.screens.tell_everything();
    assert!(party.screens.code_full_screen());
    party.screens.set_songbook(None);
    assert!(!party.screens.code_full_screen());
    party.screens.set_code_full_screen(true);
    assert!(!party.screens.code_full_screen(), "there is none");
}

// ── What is recorded, and the graphs ────────────────────────────────────

/// Player 1 sings from the start to `until_sec`, then the song stops.
fn stopped_at(until_sec: f64, media_ended: bool) -> Party {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sung[0] = C4;
    party.sing_until(until_sec);
    party.told();
    let reading = party.reading();
    assert!(if media_ended { party.screens.media_ended(reading) } else { party.screens.stop(reading) });
    party
}

fn performance(party: &Party) -> Option<Performance> {
    party.screens.performance(DateTime::UNIX_EPOCH, Some(7))
}

#[test]
fn the_song_on_the_score_screen_can_be_recorded_as_it_was_scored() {
    let mut party = stopped_at(3.5, false);

    let sung = performance(&party).unwrap();
    let score = only!(party.told(), Score).remove(0);

    assert_eq!(("s", Some(7), false), (sung.song_id.as_str(), sung.session_id, sung.finished));
    assert_eq!((Some("P1"), Some(Difficulty::Medium)), (sung.singers[0].name.as_deref(), sung.difficulty));
    let row = &score.rows[0];
    assert_eq!((row.score, row.possible_score), (sung.singers[0].score, sung.singers[0].possible_score));
    assert_close(party.clock_sec, sung.sung_sec, 9);
    assert!(!score.counts_as_play && !sung.counts_as_play(), "3.5 of 8 s");
    assert!(only!(stopped_at(4.5, false).told(), Score)[0].counts_as_play);

    assert!(party.screens.home());
    assert_eq!(None, performance(&party));
}

/// A microphone that changes hands during the song keeps its lane and points with whoever began it; an
/// unnamed voice is recorded with the microphone's name (owner, 2026-12-19).
#[test]
fn the_points_are_of_whoever_held_the_microphone_when_the_song_began() {
    let red = ScreenPlayer { singer_name: None, given_mic_name: Some("Red, taped".into()), ..player(2) };
    let mut party = Party::playing(solo(), vec![singer(1, 0), RoundSinger { player: red, ..singer(2, 0) }]);
    party.sung[0] = C4;
    party.sing_until(3.5);
    let passed = ScreenPlayer { singer_name: Some("Bob".into()), name: "Bob".into(), ..player(1) };
    party.screens.set_players(vec![passed.clone(), player(2)]);
    party.screens.set_singers(vec![RoundSinger { player: passed, ..singer(1, 0) }, singer(2, 0)]);
    let reading = party.reading();
    assert!(party.screens.stop(reading));

    let sung = performance(&party).unwrap();

    let who: Vec<(Option<&str>, Option<&str>)> =
        sung.singers.iter().map(|s| (s.name.as_deref(), s.mic_name.as_deref())).collect();
    assert_eq!(vec![(Some("P1"), None), (None, Some("Red, taped"))], who);
    assert_eq!("Red, taped", sung.singers[1].display_name());
}

#[test]
fn sung_through_is_a_stop_after_the_last_note_or_an_end_by_itself() {
    // The last note ends at 6 s, the song at 8 s.
    for (until_sec, media_ended, finished) in [(5.5, false, false), (6.1, false, true), (8.0, false, true), (3.0, true, true)] {
        let party = stopped_at(until_sec, media_ended);
        assert_eq!(finished, performance(&party).unwrap().finished, "{until_sec} {media_ended}");
    }
}

// ── The graph of the song just sung (docs/ui, rule 15) ────────────────────────────────────────────

fn assert_near(expected: f64, actual: f64, by: f64) {
    assert!((expected - actual).abs() <= by, "expected {expected}, got {actual}");
}

fn result(party: &mut Party) -> ScoreMessage {
    party.screens.stop(party.reading());
    only!(party.told(), Score).remove(0)
}

/// Rising times, as many points as times, and the last points are the score.
fn assert_whole(score: &ScoreMessage) {
    let at = &score.graph.at_sec;
    assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{at:?}");
    assert_eq!((Some(&score.graph.start_sec), Some(&score.graph.end_sec)), (at.first(), at.last()));
    for row in &score.rows {
        assert_eq!((at.len(), Some(&0), Some(&row.score)), (row.points.len(), row.points.first(), row.points.last()));
    }
}

fn points_at(score: &ScoreMessage, row: usize, sec: f64) -> i32 {
    let i = score.graph.at_sec.iter().rposition(|&at| at <= sec).unwrap();
    score.rows[row].points[i]
}

#[test]
fn the_result_has_each_singers_points_over_the_song_also_when_they_were_hidden() {
    let mut party = Party::playing(solo(), vec![singer(1, 0), singer(2, 0)]);
    party.screens.set_hide_points(true);
    party.sung[0] = C4;
    party.sing_until(2.5);
    party.sung[1] = C4;
    party.sing_until(4.5);

    let score = result(&mut party);

    assert_whole(&score);
    assert!((9..=12).contains(&score.graph.at_sec.len()), "every half second: {:?}", score.graph.at_sec);
    assert_near(4.5, score.graph.end_sec, 0.05);
    assert!(points_at(&score, 0, 2.4) > 0 && points_at(&score, 1, 2.4) == 0);
    assert!(score.rows[0].score > score.rows[1].score && score.rows[1].score > 0);
    assert!(score.graph.skipped.is_empty());
}

#[test]
fn neither_a_pause_nor_the_speed_bends_the_graphs_time() {
    let graph = |disturbed: bool| {
        let mut party = Party::playing(solo(), vec![singer(1, 0)]);
        party.sung[0] = C4;
        party.sing_until(1.5);
        if disturbed {
            party.screens.pause(party.reading());
            party.core_sec += 60.0;
            party.screens.resume(party.reading());
            party.screens.set_speed(0.5);
        }
        party.sing_until(4.5);
        result(&mut party)
    };
    let (straight, disturbed) = (graph(false), graph(true));
    assert_whole(&disturbed);
    assert_eq!(straight.graph.at_sec.len(), disturbed.graph.at_sec.len());
    for (a, b) in straight.graph.at_sec.iter().zip(&disturbed.graph.at_sec) {
        assert_near(*a, *b, 0.05);
    }
    for sec in [1.0, 2.0, 3.0, 4.0] {
        assert!((points_at(&straight, 0, sec) - points_at(&disturbed, 0, sec)).abs() < 500, "{sec} s");
    }
}

#[test]
fn a_skipped_part_is_in_the_graph_and_nobody_gains_there() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sung[0] = C4;
    party.sing_until(2.2);
    assert!(party.screens.skip(party.reading(), 4.6).is_some());
    // The player has not jumped yet: one pass still has the old time.
    party.pass();
    party.clock_sec = 4.6;
    party.sing_until(7.0);

    let score = result(&mut party);

    assert_whole(&score);
    let [[from, to]] = score.graph.skipped[..] else { panic!("{:?}", score.graph.skipped) };
    assert_near(2.2, from, 0.05);
    assert_near(4.6, to, 0.001);
    assert_eq!(points_at(&score, 0, from), points_at(&score, 0, to));
    assert!(points_at(&score, 0, from) > 0 && score.rows[0].score > points_at(&score, 0, to));
}

#[test]
fn sung_again_the_graph_begins_anew() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sung[0] = C4;
    party.sing_until(3.0);
    assert!(party.screens.skip(party.reading(), 4.5).is_some());
    assert!(result(&mut party).rows[0].score > 0);

    party.sung[0] = SILENCE;
    party.begin();
    party.sing_until(2.0);

    let again = result(&mut party);
    assert_whole(&again);
    assert!(again.graph.skipped.is_empty() && again.rows[0].points.iter().all(|&points| points == 0));
    assert_near(2.0, again.graph.end_sec, 0.05);
}

/// The words are between the lanes, each part's nearest to its own singers (docs/ui, rule 2).
#[test]
fn in_a_duet_the_singers_of_one_part_have_their_lanes_together() {
    let lanes = |voices: &[i32]| {
        let singers = (1..).zip(voices).map(|(id, &voice)| singer(id, voice)).collect();
        let mut party = Party::loaded(duet(), singers);
        party.screens.tell_everything();
        only!(party.told(), Song)[0].lanes.iter().map(|lane| (lane.player.player_id, lane.voice)).collect::<Vec<_>>()
    };
    assert_eq!(vec![(1, 0), (2, 1)], lanes(&[0, 1]));
    assert_eq!(vec![(1, 1), (2, 0)], lanes(&[1, 0]));
    assert_eq!(vec![(1, 0), (3, 0), (2, 1)], lanes(&[0, 1, 0]));
    assert_eq!(vec![(2, 1), (3, 1), (1, 0)], lanes(&[0, 1, 1]), "two above the words, one below");
    assert_eq!(vec![(1, 0), (3, 0), (2, 1), (4, 1)], lanes(&[0, 1, 0, 1]));
    assert_eq!(vec![(1, 0), (2, 0), (4, 1), (3, 0)], lanes(&[0, 0, 0, 1]), "next to the words, not at the edge");
    assert_eq!(vec![(1, 0), (2, 0), (3, 0), (4, 0)], lanes(&[0, 0, 0, 0]));
}

/// From five on the rows are the drawing's business: it gets the lanes by number, whoever sings what.
#[test]
fn from_five_singers_on_the_lanes_are_in_the_order_of_the_numbers() {
    for count in 5..=8 {
        let mut party = Party::loaded(duet(), (1..=count).map(|id| singer(id, 0)).collect());
        // As the floor may place them: not in the order of the microphones.
        party.screens.set_singers((1..=count).rev().map(|id| singer(id, i32::from(id > 2))).collect());
        party.told();
        party.screens.tell_everything();
        let lanes: Vec<_> = only!(party.told(), Song)[0].lanes.iter().map(|lane| (lane.player.player_id, lane.voice)).collect();
        assert_eq!((1..=count).map(|id| (id, usize::from(id > 2))).collect::<Vec<_>>(), lanes);
    }
}

#[test]
fn each_of_eight_singers_has_a_score_of_their_own() {
    let mut party = Party::playing(solo(), (1..=8).map(|id| singer(id, 0)).collect());
    for id in [1, 4, 5, 8] {
        party.sung[id - 1] = C4;
    }
    party.sing_until(2.5);
    let ticks = only!(party.told(), Tick);
    assert_eq!(8, ticks.last().unwrap().scores.len());

    let score = result(&mut party);

    assert_whole(&score);
    let hit: Vec<i32> = score.rows.iter().filter(|row| row.score > 0).map(|row| row.player.player_id).collect();
    assert_eq!((8, vec![1, 4, 5, 8]), (score.rows.len(), hit));
    let sung = performance(&party).unwrap();
    assert_eq!((1..=8).collect::<Vec<_>>(), sung.singers.iter().map(|s| s.player_id).collect::<Vec<_>>());
}

// ── Speed, the party rules and skipping ahead ─────────────────────────────────────────────────────

#[test]
fn speed_stays_between_half_and_double() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);

    assert_eq!(Some(0.5), party.screens.set_speed(0.1));
    assert_eq!(None, party.screens.set_speed(0.5));
    assert_eq!(Some(2.0), party.screens.set_speed(7.0));
    assert_eq!(2.0, party.screens.session().unwrap().speed);
}

#[test]
fn a_new_speed_shows_while_paused_too() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.screens.pause(party.reading());
    party.told();

    party.screens.set_speed(0.75);

    assert_eq!(0.75, only!(party.told(), Tick)[0].speed);
}

#[test]
fn every_new_song_has_normal_speed_but_keeps_the_hidden_lyrics() {
    let mut party = Party::loaded(solo(), vec![singer(1, 0)]);
    party.screens.set_lyrics_hiding(LyricsHiding::EveryOtherWord);
    party.screens.set_speed(0.5);

    assert_eq!(Ok(true), party.screens.load(duet(), None));

    assert_eq!((1.0, LyricsHiding::EveryOtherWord), (party.screens.speed(), party.screens.lyrics_hiding()));
    party.begin();
    assert_eq!(LyricsHiding::EveryOtherWord, party.screens.session().unwrap().lyrics_hiding);
}

fn speeds(steps: &[NextStep]) -> Vec<f64> {
    steps.iter().map(|s| if let NextStep::SetSpeed(speed) = s { *speed } else { panic!("{s:?}") }).collect()
}

#[test]
fn the_speed_round_rises_three_times_from_slow_to_fast() {
    let mut party = Party::loaded(solo(), vec![singer(1, 0)]);
    assert_eq!(Some(0.75), party.screens.set_speed_round(true));
    party.begin();

    party.sing_until(7.9);

    let speeds = speeds(&party.steps);
    assert_eq!(2, speeds.windows(2).filter(|w| w[1] < w[0]).count());
    assert!(speeds.iter().all(|s| (0.75..=1.5).contains(s)) && speeds.iter().any(|&s| s > 1.4));
    // At most ten changes a second of real time, and the ticks say the same speed.
    assert!((speeds.len() as f64) < (party.core_sec - 103.0) * 10.0 + 1.0);
    let ticks = only!(party.told(), Tick);
    assert!(speeds[..speeds.len() - 1].iter().all(|speed| ticks.iter().any(|t| t.speed == *speed)));

    assert_eq!(Some(1.0), party.screens.set_speed_round(false));
}

#[test]
fn the_speed_round_counts_down_before_the_speed_drops_but_not_before_the_end() {
    let mut party = Party::loaded(Song { end_ms: Some(30_000.0), ..solo() }, vec![singer(1, 0)]);
    party.screens.set_speed_round(true);
    party.begin();

    party.sing_until(29.9);

    let drops: Vec<i32> = only!(party.told(), Stage).iter().map(|s| s.speed_drop).collect();
    assert_eq!(vec![3, 2, 1, 0, 3, 2, 1, 0], drops[drops.len() - 8..]);
    assert_eq!(0, party.screens.speed_drop());
}

#[test]
fn the_drops_countdown_hides_while_paused_and_goes_when_the_speed_round_is_switched_off() {
    let mut party = Party::loaded(Song { end_ms: Some(30_000.0), ..solo() }, vec![singer(1, 0)]);
    party.screens.set_speed_round(true);
    party.begin();
    party.clock_sec = 7.7;
    party.pass();
    assert_eq!(2, party.screens.speed_drop());
    party.told();

    party.screens.pause(party.reading());
    assert_eq!(0, only!(party.told(), Stage)[0].speed_drop);
    party.screens.resume(party.reading());
    party.core_sec += 0.2;
    party.pass();
    assert_eq!(2, party.screens.speed_drop());
    party.told();

    party.screens.set_speed_round(false);
    assert_eq!(0, only!(party.told(), Stage)[0].speed_drop);
}

#[test]
fn the_speed_round_keeps_the_speed_to_itself_and_starts_every_song_slow() {
    let mut party = Party::loaded(solo(), vec![singer(1, 0)]);
    party.screens.set_speed_round(true);
    assert_eq!(None, party.screens.set_speed(2.0));
    party.begin();
    party.sing_until(7.9);
    let last = party.screens.speed();
    assert!(last > 1.4);
    party.screens.stop(party.reading());
    assert_eq!(last, only!(party.told(), Score)[0].speed);

    // Sung again, and the next song.
    party.screens.play(party.core_sec);
    assert_eq!(0.75, party.screens.speed());
    party.screens.cancel_countdown();
    party.screens.load(duet(), None).unwrap();
    assert_eq!(0.75, party.screens.speed());
}

#[test]
fn the_speed_round_switched_on_in_the_song_has_the_speed_of_its_place() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sing_until(4.0);

    // Halfway through the second ramp.
    let speed = party.screens.set_speed_round(true).unwrap();

    assert!((0.84..0.86).contains(&speed), "{speed}");
    assert_eq!(None, party.screens.set_speed_round(true));
}

#[test]
fn each_singer_is_judged_on_their_own_difficulty() {
    let on = |difficulty, id| RoundSinger { difficulty, ..singer(id, 0) };
    let mut party = Party::playing(solo(), vec![on(Difficulty::Easy, 1), on(Difficulty::Hard, 2)]);
    party.sung = [C4 + 2.0; 8];
    party.sing_until(2.1);
    party.told();

    party.screens.stop(party.reading());

    let rows = only!(party.told(), Score).remove(0).rows;
    assert_eq!(
        vec![(1800, Difficulty::Easy), (0, Difficulty::Hard)],
        rows.iter().map(|r| (r.score, r.difficulty)).collect::<Vec<_>>()
    );
}

/// From inside the first phrase into the second: the jump takes the first one's rest and the second one's beginning.
#[test]
fn what_was_skipped_counts_for_nobody() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sung[0] = C4;
    party.sing_until(12.1 * BEAT_SEC);
    party.told();

    let target = party.screens.skip(party.reading(), 28.0 * BEAT_SEC).unwrap();
    assert_eq!(28.0 * BEAT_SEC, target);
    party.clock_sec = target;

    let told = party.told();
    assert_eq!(vec!["song", "tick"], kinds(&told));
    let tick = only!(told, Tick).remove(0);
    assert_eq!((target, vec![500]), (tick.clock_sec, tick.scores));
    assert_eq!(vec![8, 9, 10, 11, 12], tick.beats.iter().map(|b| b.beat).collect::<Vec<_>>());

    // Neither of the two phrases is rated, the third is.
    party.sing_until(4.5);
    assert!(only!(party.told(), Phrase).is_empty());
    party.sing_until(8.2);
    let told = party.told();
    assert_eq!(vec![true], only!(told, Phrase).iter().map(|p| p.full).collect::<Vec<_>>());
    party.screens.stop(party.reading());
    let score = only!(party.told(), Score).remove(0);
    let reached = 500 + 400 + 1800;
    assert_eq!((true, None), (score.skipped_notes, score.stopped_at_sec));
    assert_eq!((reached, reached), (score.rows[0].score, score.rows[0].possible_score));
}

#[test]
fn skipping_goes_only_forward_and_only_in_the_song() {
    let mut party = Party::loaded(solo(), vec![singer(1, 0)]);
    assert_eq!(None, party.screens.skip(party.reading(), 3.0));
    party.begin();
    party.sing_until(3.0);
    party.told();

    assert_eq!(None, party.screens.skip(party.reading(), 1.0));
    assert_eq!(None, party.screens.skip(party.reading(), 3.5));
    assert!(party.told().is_empty());

    // Also while paused; past the end it goes to the end, and there the song is over.
    party.screens.pause(party.reading());
    assert_eq!(Some(8.0), party.screens.skip(party.reading(), 3.0 + SKIP_STEP_SEC));
    party.clock_sec = 8.0;
    assert_eq!(None, party.pass());
    party.screens.resume(party.reading());
    assert_eq!(Some(NextStep::StopSong), party.pass());
}

#[test]
fn skipping_to_the_lyrics_goes_three_seconds_before_them() {
    let late = LyricLine::new(160, vec![note(160, 8)]);
    let song = Song { notes: Some(vec![NoteTrack::new(0, vec![late])]), end_ms: None, ..solo() };
    let mut party = Party::playing(song, vec![singer(1, 0)]);

    assert_eq!(Some(17.0), party.screens.lyrics_skip_target(party.reading()));
    assert_eq!(Some(17.0), party.screens.skip(party.reading(), 17.0));
    party.clock_sec = 17.0;

    assert_eq!(None, party.screens.lyrics_skip_target(party.reading()));
    party.screens.stop(party.reading());
    assert!(!only!(party.told(), Score)[0].skipped_notes);
    assert_eq!(None, party.screens.lyrics_skip_target(ClockReading::default()));
}

#[test]
fn a_result_keeps_each_singers_part_and_rates_their_own_track() {
    let chart = Song { voice1: Some("Freddie Mercury".into()), voice2: Some("David Bowie".into()), ..duet() };
    let mut party = Party::playing(chart, vec![singer(1, 1), singer(2, 0)]);
    party.sung[1] = C4;
    party.sing_until(2.5);
    party.screens.stop(party.reading());
    let score = only!(party.told(), Score).remove(0);
    let late = &score.rows[0];
    assert_eq!((late.voice, late.voice_name.as_deref()), (Some(1), Some("David Bowie")));
    assert_eq!((late.notes_hit_percent, late.best_line, late.rating), (None, None, None));
    let first = &score.rows[1];
    assert_eq!((first.voice, first.voice_name.as_deref()), (Some(0), Some("Freddie Mercury")));
    assert_eq!(
        (first.notes_hit_percent, first.best_line, first.best_line_rating, first.rating),
        (Some(100), Some(1), Some(8), Some(8))
    );
}

#[test]
fn updated_standings_and_the_next_song_keep_the_same_result_and_do_not_repeat() {
    let mut party = stopped_at(4.5, false);
    let mut expected = only!(party.told(), Score).remove(0);
    assert!(expected.rows[0].voice.is_none());
    let next = NextSong { title: "Houdini".into(), artist: "Dua Lipa".into(), singers: vec!["Ola".into()] };
    let tonight = vec![Standing { name: "Anna".into(), color: "blue".into(), mark: MicMark::Ring, score: 12345 }];
    party.screens.set_tonight(tonight.clone());
    expected.tonight = tonight.clone();
    assert_eq!(party.told(), [GameMessage::Score(expected.clone())]);
    party.screens.set_next(Some(next.clone()));
    expected.next = Some(next.clone());
    assert_eq!(only!(party.told(), Score), [expected]);
    party.screens.set_tonight(tonight);
    party.screens.set_next(Some(next));
    assert!(party.told().is_empty());
    party.screens.set_next(None);
    assert_eq!(only!(party.told(), Score).remove(0).next, None);
}

/// The view forgets what was sung with every song message.
#[test]
fn a_song_queued_while_another_is_sung_leaves_what_was_sung_on_the_screen() {
    let mut party = Party::playing(solo(), vec![singer(1, 0)]);
    party.sung[0] = C4;
    party.sing_until(3.5);
    party.told();

    party.screens.set_next(Some(NextSong { title: "Houdini".into(), artist: "Dua Lipa".into(), singers: vec![] }));

    let told = party.told();
    assert_eq!(vec!["song", "tick"], kinds(&told));
    assert!(!only!(told, Tick)[0].beats.is_empty());
}
