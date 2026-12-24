use std::sync::{Arc, Mutex};

use uk_app::Sung;
use uk_app::hearing::Hearing;
use uk_app::ports::{Microphones, SongPlayer};
use uk_app::rehearsal::{SilentPlayer, VirtualClock};
use uk_app::stage::{Stage, StageEvent, StartCancel};
use uk_audio::mics::MicPace;
use uk_core::game::{Difficulty, LyricsHiding, Singer};
use uk_core::playback::{GameClock, PlaybackState};
use uk_core::players::{MicBinding, MicChannelSide, PlayerConfig};
use uk_core::screens::{GameMessage, MicReading, NextSong, ScreenSettings, SongbookCode};
use uk_core::songs::Song;
use uk_core::songs::ultrastar_parser::{parse_notes, parse_song};

/// Ten seconds, then four more until it ends.
const CHART: &str = "#TITLE:T\n#ARTIST:A\n#MP3:a.mp3\n#BPM:150\n#GAP:0\n: 0 10 0 la\n: 40 10 4 la\n- 60\n: 90 10 7 la\nE\n";

fn song() -> Song {
    Song { notes: Some(parse_notes(CHART)), ..parse_song("/a/a.txt", "a", CHART).unwrap() }
}

/// Microphones that always hear the same, and a song that writes down what it was told.
struct Band {
    clock: VirtualClock,
    inner: SilentPlayer,
    players: Mutex<Vec<PlayerConfig>>,
    log: Mutex<Vec<String>>,
    /// Why it cannot be rewound.
    broken: Mutex<Option<&'static str>>,
    /// What happens while it is rewound.
    meanwhile: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// Player 1 sings the chart, this much late, instead of one tone.
    late_sec: Mutex<Option<f64>>,
    shared_pitch: Mutex<Option<f64>>,
    /// Of the open microphones.
    pace: Mutex<MicPace>,
}

impl Band {
    fn say(&self, what: impl Into<String>) {
        self.log.lock().unwrap().push(what.into());
    }
}

impl GameClock for Band {
    fn position_sec(&self) -> f64 {
        self.inner.position_sec()
    }
    fn is_running(&self) -> bool {
        self.inner.is_running()
    }
    fn speed(&self) -> f64 {
        self.inner.speed()
    }
}

impl SongPlayer for Band {
    fn play(&self) {
        self.say("play");
        self.inner.play();
    }
    fn pause(&self) {
        self.say("pause");
        self.inner.pause();
    }
    fn set_speed(&self, speed: f64) {
        self.say(format!("speed {speed}"));
        self.inner.set_speed(speed);
    }
    fn seek(&self, sec: f64) {
        self.say(format!("seek {sec}"));
        self.inner.seek(sec);
    }
    fn rewind(&self) -> Result<(), String> {
        self.say("rewind");
        if let Some(meanwhile) = self.meanwhile.lock().unwrap().take() {
            meanwhile();
        }
        self.broken.lock().unwrap().map_or_else(|| self.inner.rewind(), |why| Err(why.into()))
    }
    fn length_sec(&self) -> Option<f64> {
        self.inner.length_sec()
    }
}

impl Microphones for Band {
    fn players(&self) -> Vec<PlayerConfig> {
        self.players.lock().unwrap().clone()
    }
    fn mic_delay_ms(&self, player_id: i32) -> f64 {
        f64::from(player_id) * 10.0
    }
    fn output_latency_ms(&self) -> f64 {
        0.0
    }
    fn start(&self, player_ids: &[i32]) {
        self.say(format!("mics {player_ids:?}"));
    }
    fn read(&self, readings: &mut Vec<MicReading>) {
        if let Some(midi_note) = *self.shared_pitch.lock().unwrap() {
            *readings = (1..=2).map(|player_id| MicReading { player_id, midi_note, level: 0.5 }).collect();
            return;
        }
        let midi_note = self.late_sec.lock().unwrap().map_or(60.0, |late_sec| {
            let beat = ((self.inner.position_sec() - late_sec) * 10.0).floor() as i32;
            let tracks = parse_notes(CHART);
            let note = tracks[0].all_notes().find(|n| (n.start_beat..n.end_beat()).contains(&beat));
            note.map_or(-1.0, |n| f64::from(n.us_pitch) + 60.0)
        });
        *readings = vec![MicReading { player_id: 1, midi_note, level: 0.5 }];
    }
    fn pace(&self) -> MicPace {
        *self.pace.lock().unwrap()
    }
    fn stop(&self) {
        *self.pace.lock().unwrap() = MicPace::default();
        self.say("mics off");
    }
}

struct Setup {
    stage: Arc<Stage>,
    band: Arc<Band>,
    sent: Arc<Mutex<Vec<GameMessage>>>,
    events: Arc<Mutex<Vec<StageEvent>>>,
}

fn setup() -> Setup {
    let clock = VirtualClock::default();
    let mut players: Vec<PlayerConfig> = (1..=4).map(PlayerConfig::new).collect();
    for player in &mut players[..2] {
        player.mic = Some(MicBinding::new(format!("mic {}", player.id), MicChannelSide::Mono));
    }
    let band = Arc::new(Band {
        inner: SilentPlayer::new(clock.clone(), Some(14.0)),
        clock: clock.clone(),
        players: Mutex::new(players),
        log: Mutex::default(),
        broken: Mutex::default(),
        meanwhile: Mutex::default(),
        late_sec: Mutex::default(),
        shared_pitch: Mutex::default(),
        pace: Mutex::default(),
    });
    let sent: Arc<Mutex<Vec<GameMessage>>> = Arc::default();
    let events: Arc<Mutex<Vec<StageEvent>>> = Arc::default();
    let (to, heard) = (sent.clone(), events.clone());
    let stage = Stage::new(
        band.clone(),
        ScreenSettings::default(),
        move || clock.now_sec(),
        Box::new(move |message| to.lock().unwrap().push(message.clone())),
        move |event| heard.lock().unwrap().push(event),
    );
    stage.show();
    stage.load(song(), band.clone()).unwrap();
    stage.set_singers((1..=3).map(|player_id| Singer { player_id, voice: 0 }).collect());
    Setup { stage: Arc::new(stage), band, sent, events }
}

impl Setup {
    fn pass(&self, seconds: f64) {
        for _ in 0..(seconds / 0.016).round() as u32 {
            self.band.clock.pass_us(16_000);
            self.stage.pass();
        }
    }

    fn state(&self) -> PlaybackState {
        self.stage.view().state
    }

    fn log(&self) -> Vec<String> {
        std::mem::take(&mut *self.band.log.lock().unwrap())
    }

    fn sent(&self) -> Vec<GameMessage> {
        std::mem::take(&mut *self.sent.lock().unwrap())
    }

    fn notices(&self) -> Vec<String> {
        let events = std::mem::take(&mut *self.events.lock().unwrap());
        events.into_iter().filter_map(|e| if let StageEvent::Notice(n) = e { Some(n.title.into()) } else { None }).collect()
    }

    /// Since the last time asked.
    fn sung(&self) -> Vec<Sung> {
        let events = std::mem::take(&mut *self.events.lock().unwrap());
        events.into_iter().filter_map(|e| if let StageEvent::Sung(sung) = e { Some(*sung) } else { None }).collect()
    }

    fn sing(&self) {
        self.stage.play();
        self.pass(4.0);
        assert_eq!(PlaybackState::Playing, self.state());
        self.log();
        self.sent();
    }
}

fn scores(sent: &[GameMessage]) -> Vec<i32> {
    let score = sent.iter().find_map(|m| if let GameMessage::Score(s) = m { Some(s) } else { None });
    score.map(|s| s.rows.iter().map(|r| r.score).collect()).unwrap_or_default()
}

#[test]
fn three_two_one_and_to_the_end() {
    let setup = setup();
    setup.log();
    setup.sent();
    setup.stage.play();
    setup.pass(2.9);
    let countdowns: Vec<i32> =
        setup.sent().iter().filter_map(|m| if let GameMessage::Stage(s) = m { Some(s.countdown) } else { None }).collect();
    assert_eq!([3, 2, 1], countdowns[..]);
    assert!(setup.log().is_empty(), "nothing plays yet");
    setup.pass(0.2);
    assert_eq!(["mics [1, 2]", "speed 1", "play"], setup.log()[..], "player 3 has no microphone");
    setup.pass(3.0);
    let position = setup.stage.view().position.unwrap();
    assert!(position.running && (position.clock_sec - 3.0).abs() < 0.2, "{position:?}");
    setup.pass(12.0);
    assert_eq!(PlaybackState::Score, setup.state());
    assert_eq!(["pause", "mics off"], setup.log()[..]);
    let scores = scores(&setup.sent());
    assert!(scores.len() == 2 && scores[0] > 0 && scores[1] == 0, "{scores:?}");
    assert_eq!([1], setup.stage.sung_into()[..], "nobody sang into the other one");
    assert!(setup.notices().is_empty());
}

#[test]
fn how_late_the_song_was_heard_is_known_until_the_next_one() {
    let setup = setup();
    assert_eq!(None, setup.stage.hearing());
    *setup.band.late_sec.lock().unwrap() = Some(0.1);
    setup.stage.play();
    setup.pass(5.0);
    let pace = MicPace { slips: 1, slipped_ms: 10.4, longest_gap_ms: 72.0 };
    *setup.band.pace.lock().unwrap() = pace;
    assert_eq!(pace, setup.stage.hearing().unwrap().mic, "while it runs");
    setup.pass(13.0);
    assert_eq!(PlaybackState::Score, setup.state());
    let Hearing { tones, not_heard, median_ms, highest_ms, mic } = setup.stage.hearing().unwrap();
    assert!(tones >= 2 && not_heard == 0, "{tones} heard, {not_heard} not");
    assert!((100.0..120.0).contains(&median_ms) && highest_ms < 120.0, "{median_ms} {highest_ms}");
    assert_eq!(pace, mic, "the microphones are closed by now");

    setup.stage.home();
    setup.stage.set_singers(vec![]);
    assert!(setup.stage.hearing().is_some(), "until the next one starts");
    setup.stage.play();
    setup.pass(4.0);
    assert_eq!(None, setup.stage.hearing(), "nobody sings");
}

#[test]
fn every_number_of_the_countdown_is_told() {
    let setup = setup();
    let mut told = vec![];
    setup.stage.play();
    for _ in 0..250 {
        if setup.events.lock().unwrap().drain(..).any(|e| e == StageEvent::Changed) {
            told.push(setup.stage.view().countdown);
        }
        setup.pass(0.016);
    }
    told.dedup();
    assert_eq!([3, 2, 1, 0], told[..]);
}

#[test]
fn a_song_is_told_once_when_its_scores_open() {
    let setup = setup();
    setup.band.players.lock().unwrap()[0].singer_name = Some("Ala".into());
    setup.sing();
    setup.stage.pause();
    setup.stage.resume();
    assert!(setup.sung().is_empty());
    setup.pass(15.0);
    let [Sung { song, performance }] = &setup.sung()[..] else { panic!("one song was sung") };
    assert_eq!(("T", None), (song.title.as_str(), song.notes.as_ref()));
    assert!(performance.finished && performance.sung_sec > 9.0, "{performance:?}");
    let singers: Vec<_> = performance.singers.iter().map(|s| (s.player_id, s.name.as_deref(), s.score > 0)).collect();
    assert_eq!([(1, Some("Ala"), true), (2, None, false)], singers[..]);
    assert!(performance.started_at_utc <= chrono::Utc::now());

    setup.stage.home();
    assert!(setup.sung().is_empty());
    setup.sing();
    setup.stage.stop();
    let [again] = &setup.sung()[..] else { panic!("and again") };
    assert!(!again.performance.finished, "broken off");
}

/// Docs/ui, rule 14: no timer, and nothing but a hand or the next song.
#[test]
fn the_result_stays_until_it_is_closed_or_the_next_song_comes() {
    let sung = || {
        let setup = setup();
        assert!(!setup.stage.close_result(), "nothing to close");
        setup.sing();
        assert!(!setup.stage.view().result_open && !setup.stage.close_result());
        setup.stage.stop();
        setup
    };
    let is_open = |setup: &Setup| setup.stage.view().result_open;

    let party = sung();
    party.pass(60.0);
    party.stage.set_next(Some(NextSong { title: "Queued".into(), artist: "A".into(), singers: vec![] }));
    party.stage.set_next(None);
    party.stage.set_tonight(vec![]);
    party.stage.set_singers(vec![]);
    party.stage.players_changed();
    party.stage.show();
    assert!(is_open(&party));
    party.events.lock().unwrap().clear();
    assert!(party.stage.close_result() && !is_open(&party) && !party.stage.close_result());
    assert!(party.events.lock().unwrap().contains(&StageEvent::Changed), "the window and the phones hear of it");
    party.stage.show();
    assert!(!is_open(&party) && party.state() == PlaybackState::Score);

    let loaded = sung();
    loaded.stage.load(song(), loaded.band.clone()).unwrap();
    assert!(!is_open(&loaded));

    let again = sung();
    again.stage.close_result();
    again.sing();
    again.stage.stop();
    assert!(is_open(&again), "the next result is another one");
}

#[test]
fn again_from_the_scores_means_rewinding() {
    let setup = setup();
    setup.sing();
    setup.stage.stop();
    assert_eq!(PlaybackState::Score, setup.state());
    setup.log();
    setup.stage.play();
    assert_eq!(PlaybackState::Countdown, setup.state());
    assert_eq!(["rewind"], setup.log()[..]);
    setup.stage.stop();
    assert_eq!(PlaybackState::Loaded, setup.state(), "nothing was sung yet, so no scores");

    setup.sing();
    setup.stage.ended();
    *setup.band.broken.lock().unwrap() = Some("the file is gone");
    setup.stage.home();
    assert_eq!((PlaybackState::Score, false), (setup.state(), setup.stage.view().busy));
    assert_eq!(["Song cannot be played again"], setup.notices()[..]);
}

#[test]
fn a_start_is_taken_back_only_while_it_counts_down_and_only_that_one() {
    let setup = setup();
    assert_eq!((None, StartCancel::TooLate), (setup.stage.start(), setup.stage.cancel_start(0)), "nothing has started");
    setup.stage.play();
    let first = setup.stage.start().unwrap();
    assert_eq!(3.0, first.left_sec);
    setup.pass(1.0);
    assert!((1.9..=2.1).contains(&setup.stage.start().unwrap().left_sec));
    assert_eq!(StartCancel::Done, setup.stage.cancel_start(first.id));
    assert_eq!((None, PlaybackState::Loaded), (setup.stage.start(), setup.state()));

    setup.stage.play();
    let second = setup.stage.start().unwrap();
    assert_ne!(first.id, second.id);
    assert_eq!(StartCancel::Already, setup.stage.cancel_start(first.id), "a second phone");
    assert_eq!(PlaybackState::Countdown, setup.state());
    setup.pass(4.0);
    assert_eq!(PlaybackState::Playing, setup.state());
    assert_eq!((None, StartCancel::TooLate), (setup.stage.start(), setup.stage.cancel_start(second.id)));
    assert_eq!(PlaybackState::Playing, setup.state());
    assert!(setup.sung().is_empty(), "nothing for the history");
}

/// The rewound one belongs to a song that is no longer there.
#[test]
fn another_song_while_one_is_rewound() {
    for why in [None, Some("the file is gone")] {
        let setup = setup();
        setup.sing();
        setup.stage.stop();
        *setup.band.broken.lock().unwrap() = why;
        let next = Arc::new(SilentPlayer::new(setup.band.clock.clone(), Some(14.0)));
        let (stage, player) = (setup.stage.clone(), next.clone());
        *setup.band.meanwhile.lock().unwrap() = Some(Box::new(move || {
            assert!(stage.view().busy);
            stage.load(song(), player).unwrap();
            assert!(!stage.view().busy);
        }));
        setup.stage.play();
        assert_eq!((PlaybackState::Loaded, false), (setup.state(), setup.stage.view().busy));
        assert!(setup.notices().is_empty());
        setup.stage.play();
        assert_eq!(PlaybackState::Countdown, setup.state());
    }
}

#[test]
fn a_song_that_is_no_longer_wanted_is_not_told() {
    let setup = setup();
    setup.sing();
    setup.stage.stop();
    *setup.band.broken.lock().unwrap() = Some("");
    setup.stage.play();
    assert_eq!((PlaybackState::Score, false), (setup.state(), setup.stage.view().busy));
    assert!(setup.notices().is_empty());
}

#[test]
fn an_end_that_comes_late_stops_nothing() {
    let setup = setup();
    setup.stage.play();
    setup.stage.ended();
    assert_eq!(PlaybackState::Countdown, setup.state());
}

#[test]
fn pause_skips_and_speed_reach_the_player() {
    let setup = setup();
    setup.sing();
    setup.stage.pause();
    setup.pass(5.0);
    assert_eq!(PlaybackState::Paused, setup.state());
    assert!(setup.stage.skip_to(2.5) && !setup.stage.skip_to(2.0), "never back");
    setup.stage.set_speed(0.75);
    setup.stage.resume();
    assert_eq!(["pause", "seek 2.5", "speed 0.75", "play"], setup.log()[..]);
    setup.stage.set_speed_round(true);
    setup.stage.set_speed(2.0);
    setup.pass(1.0);
    let speeds = setup.log();
    assert!(speeds.len() > 5 && speeds.iter().all(|said| said.starts_with("speed ") && said != "speed 2"), "{speeds:?}");
    setup.stage.set_speed_round(false);
    assert!(setup.stage.skip_forward());
    assert_eq!("speed 1", setup.log()[0]);
    assert!(!setup.stage.view().speed_round && !setup.stage.skip_to_lyrics());
}

#[test]
fn keep_carries_manual_speed_and_switching_it_off_resets_only_the_next_song() {
    let setup = setup();
    let stage = &setup.stage;
    assert!(!stage.keep());
    stage.set_speed(1.25);
    stage.set_keep(true);
    stage.unload();
    stage.load(song(), setup.band.clone()).unwrap();
    assert_eq!(stage.view().speed, 1.25);
    stage.set_speed_round(true);
    stage.set_lyrics_hiding(LyricsHiding::All);
    stage.set_hide_notes(true);
    stage.set_hide_points(true);
    stage.set_keep(false);
    assert!(stage.hidden().notes && stage.view().speed_round);
    stage.unload();
    stage.load(song(), setup.band.clone()).unwrap();
    let view = stage.view();
    assert_eq!((view.speed, view.speed_round, view.lyrics_hiding), (1.0, false, LyricsHiding::None));
    assert_eq!(stage.hidden(), Default::default());
}

#[test]
fn the_party_rules_stay_for_the_next_song() {
    let setup = setup();
    setup.stage.set_keep(true);
    setup.stage.set_lyrics_hiding(LyricsHiding::LastWord);
    setup.stage.set_speed_round(true);
    setup.log();
    setup.stage.unload();
    setup.stage.load(song(), setup.band.clone()).unwrap();
    assert_eq!(["speed 0.75"], setup.log()[..]);
    let view = setup.stage.view();
    assert_eq!((LyricsHiding::LastWord, true, 0.75), (view.lyrics_hiding, view.speed_round, view.speed));
}

#[test]
fn hidden_notes_and_points_are_told_to_the_game_and_stay_for_the_next_song() {
    let setup = setup();
    setup.stage.set_keep(true);
    setup.sent();
    setup.stage.set_hide_notes(true);
    setup.stage.set_hide_points(true);
    let told = |sent: &[GameMessage]| sent.iter().any(|m| matches!(m, GameMessage::Song(s) if s.hide_notes && s.hide_points));
    assert!(told(&setup.sent()));
    setup.stage.unload();
    setup.stage.load(song(), setup.band.clone()).unwrap();
    assert!(told(&setup.sent()));
    assert_eq!(setup.stage.hidden(), uk_app::stage::Hidden { notes: true, points: true });
}

#[test]
fn each_singer_is_judged_by_their_own_difficulty() {
    let setup = setup();
    setup.band.players.lock().unwrap()[1].difficulty = Some(Difficulty::Hard);
    setup.sing();
    setup.stage.stop();
    let sent = setup.sent();
    let score = sent.iter().find_map(|m| if let GameMessage::Score(s) = m { Some(s) } else { None }).unwrap();
    assert_eq!(vec![Difficulty::Easy, Difficulty::Hard], score.rows.iter().map(|r| r.difficulty).collect::<Vec<_>>());
}

#[test]
fn the_same_pitch_scores_differently_for_two_singers_in_one_song() {
    let setup = setup();
    *setup.band.shared_pitch.lock().unwrap() = Some(61.0);
    setup.band.players.lock().unwrap()[0].difficulty = Some(Difficulty::Hard);
    let singer = |player_id| Singer { player_id, voice: 0 };
    setup.stage.set_lineup(vec![(singer(1), Difficulty::Easy), (singer(2), Difficulty::Hard)]);
    setup.stage.players_changed();
    setup.sing();
    setup.stage.set_lineup(vec![(singer(1), Difficulty::Hard), (singer(2), Difficulty::Easy)]);
    setup.pass(14.0);
    let sent = setup.sent();
    let score = sent.iter().find_map(|m| if let GameMessage::Score(s) = m { Some(s) } else { None }).unwrap();
    let row = |id| score.rows.iter().find(|r| r.player.player_id == id).unwrap();
    assert_eq!((row(1).difficulty, row(2).difficulty), (Difficulty::Easy, Difficulty::Hard));
    assert!(row(1).score > 0);
    assert_eq!(row(2).score, 0);
}

/// The page was loaded again.
#[test]
fn a_view_that_comes_late_gets_everything() {
    let setup = setup();
    setup.sing();
    setup.stage.show();
    let sent = setup.sent();
    assert!(sent.iter().any(|m| matches!(m, GameMessage::Song(s) if s.lanes.len() == 2 && s.timeline.is_some())));
    assert!(sent.iter().any(|m| matches!(m, GameMessage::Stage(s) if s.state == PlaybackState::Playing)));
    assert!(sent.iter().any(|m| matches!(m, GameMessage::Tick(_))));
    assert_eq!(PlaybackState::Playing, setup.state());
}

#[test]
fn everyone_with_a_microphone_is_on_the_screen() {
    let setup = setup();
    let on_screen = || {
        let players = |m: &GameMessage| if let GameMessage::Display(d) = m { Some(d.players.clone()) } else { None };
        setup.sent().iter().rev().find_map(players).unwrap().iter().map(|p| p.player_id).collect::<Vec<_>>()
    };
    assert_eq!([1, 2], on_screen()[..]);
    setup.band.players.lock().unwrap()[3].mic = Some(MicBinding::new("mic 4", MicChannelSide::Mono));
    setup.stage.players_changed();
    assert_eq!([1, 2, 4], on_screen()[..]);
}

/// It is there before the game view, which comes up with the countdown.
#[test]
fn the_songbooks_code_fills_the_window_until_the_countdown() {
    let setup = setup();
    setup.stage.set_songbook(SongbookCode::new("http://192.168.1.2:5055", None));
    setup.stage.set_code_full_screen(true);
    setup.stage.show();
    assert!(setup.stage.view().code_full_screen);
    setup.stage.play();
    assert!(!setup.stage.view().code_full_screen, "never over the lyrics");
}

#[test]
fn a_lost_speaker_stops_and_rewinds() {
    let setup = setup();
    setup.sing();
    setup.stage.output_lost("JBL");
    assert_eq!(PlaybackState::Loaded, setup.state());
    assert_eq!(["Game output disconnected — song stopped"], setup.notices()[..]);
}

#[test]
fn a_song_without_notes_or_during_another_is_refused() {
    let setup = setup();
    assert!(setup.stage.load(Song { notes: None, ..song() }, setup.band.clone()).is_err());
    setup.sing();
    assert!(setup.stage.load(song(), setup.band.clone()).is_err());
    setup.stage.unload();
    assert_eq!(PlaybackState::Playing, setup.state());
}

#[test]
fn it_runs_by_itself_and_ends_with_its_owner() {
    let clock = VirtualClock::default();
    let setup = setup();
    drop(clock);
    setup.stage.run();
    setup.stage.play();
    setup.band.clock.pass_us(3_100_000);
    crate::room::until("the song begins", || setup.state() == PlaybackState::Playing);
    setup.log();
    let Setup { stage, band, .. } = setup;
    drop(stage);
    assert_eq!(["pause", "mics off"], band.log.lock().unwrap()[..]);
}
