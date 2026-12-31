use std::f64::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tempfile::TempDir;
use uk_app::desk::{AudioDesk, DeskEvent, Mic, QuietMicHint, Side};
use uk_app::ports::{Channel, Microphones};
use uk_app::{Notice, NoticeAction, NoticeKind, SaidArg};
use uk_audio::InputAccess;
use uk_audio::monitor::LatencyTest;
use uk_core::game::Difficulty;
use uk_core::players::{MicBinding, MicChannelSide, PlayerConfig};
use uk_core::settings::SettingsStore;
use uk_store::JsonSettingsStore;
use uk_store::documents::{Document, OutputsDocument, PlayersDocument};

use crate::room::{Boxes, Room, mic, speaker, until};

struct Setup {
    room: Arc<Room>,
    boxes: Arc<Boxes>,
    desk: AudioDesk,
    events: Arc<Mutex<Vec<DeskEvent>>>,
    folder: TempDir,
}

fn sing_star(side: Side) -> Option<Mic> {
    Some(Mic { device_id: "SingStar".into(), side })
}

fn tone(sec: f64) -> f32 {
    (0.2 * (TAU * 220.0 * sec).sin()) as f32
}

/// Two microphones and two speakers; player 1 has the dongle's left side, player 2 its right one.
fn setup() -> Setup {
    let players = vec![
        PlayerConfig { mic: Some(MicBinding::new("SingStar", MicChannelSide::Left)), ..PlayerConfig::new(1) },
        PlayerConfig { mic: Some(MicBinding::new("SingStar", MicChannelSide::Right)), ..PlayerConfig::new(2) },
        PlayerConfig::new(3),
        PlayerConfig::new(4),
    ];
    setup_with(players, |_, _| {})
}

fn setup_with(players: Vec<PlayerConfig>, before: impl FnOnce(&Room, &JsonSettingsStore)) -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let store = JsonSettingsStore::new(folder.path());
    PlayersDocument { players }.save(&store).unwrap();
    let room = Room::with(vec![mic("SingStar", 2), mic("Headset", 1), speaker("Built-in"), speaker("JBL")]);
    let boxes = Boxes::with(&["Built-in", "JBL"]);
    before(&room, &store);
    let events: Arc<Mutex<Vec<DeskEvent>>> = Arc::default();
    let heard = events.clone();
    let desk = AudioDesk::new(room.clone(), boxes.clone(), store, move |event| heard.lock().unwrap().push(event));
    desk.look_at_speakers();
    events.lock().unwrap().clear();
    Setup { room, boxes, desk, events, folder }
}

impl Setup {
    fn store(&self) -> JsonSettingsStore {
        JsonSettingsStore::new(self.folder.path())
    }

    fn saved(&self) -> Vec<PlayerConfig> {
        PlayersDocument::load(&self.store()).players
    }

    fn take(&self) -> Vec<DeskEvent> {
        std::mem::take(&mut *self.events.lock().unwrap())
    }

    fn notices(&self) -> Vec<Notice> {
        let notice = |event| {
            if let DeskEvent::Notice(notice) = event { Some(notice) } else { None }
        };
        self.take().into_iter().filter_map(notice).collect()
    }
}

#[test]
fn a_microphone_saved_with_its_card_number_is_recognised() {
    let mut player = PlayerConfig::new(1);
    player.mic = Some(MicBinding::new("SingStar (hw:3,0)", MicChannelSide::Right));
    let setup = setup_with(vec![player, PlayerConfig::new(2), PlayerConfig::new(3), PlayerConfig::new(4)], |room, store| {
        room.also_called("SingStar", "SingStar (hw:3,0)");
        let legacy = serde_json::json!({"mic": MicBinding::new("SingStar (hw:3,0)", MicChannelSide::Left)});
        store.save("dj-mic", &legacy).unwrap();
    });
    assert_eq!(sing_star(Side::Right), setup.desk.view().input.players[0].mic);
    assert_eq!(Some(MicBinding::new("SingStar", MicChannelSide::Right)), setup.saved()[0].mic);
    assert!(setup.room.open().is_empty(), "old announcement input is ignored");
}

#[test]
fn two_players_cannot_have_the_same_input() {
    let setup = setup();
    assert!(setup.desk.set_mic(3, sing_star(Side::Left)).unwrap_err().contains("Microphone 1"));
    assert!(setup.desk.set_mic(3, sing_star(Side::Mono)).is_err(), "both sides are somebody's");
    setup.desk.set_mic(2, None).unwrap();
    setup.desk.set_mic(3, sing_star(Side::Right)).unwrap();
    assert_eq!(Some(MicBinding::new("SingStar", MicChannelSide::Right)), setup.saved()[2].mic);
    assert!(setup.take().contains(&DeskEvent::PlayersChanged));

    let view = setup.desk.view();
    let of_fourth: Vec<(String, Option<String>)> =
        view.input.players[3].mic_options.iter().map(|o| (o.label.clone(), o.used_by.clone())).collect();
    let expected = [
        ("SingStar — Left", Some("Microphone 1")),
        ("SingStar — Right", Some("Microphone 3")),
        ("SingStar — Mono (L+R)", Some("Microphone 1")),
        ("Headset", None),
    ];
    assert_eq!(expected.map(|(label, user)| (label.to_owned(), user.map(str::to_owned))), of_fourth[..]);
}

#[test]
fn the_knobs_are_kept_rounded_and_a_boost_apart() {
    let setup = setup();
    setup.desk.set_input_gain_db(1, 6.3).unwrap();
    setup.desk.set_gate_db(1, -44.6).unwrap();
    setup.desk.set_mix_gain(1, 0.456).unwrap();
    setup.desk.set_mix_muted(1, true).unwrap();
    setup.desk.set_mix_gain(2, 10.0).unwrap();
    setup.desk.set_active(3, true).unwrap();
    let saved = setup.saved();
    assert_eq!((2.1135, 0.46, true), (saved[0].input_gain, saved[0].mix_gain, saved[0].mix_muted));
    assert!((saved[0].threshold - 10f64.powf(-45.0 / 20.0)).abs() < 1e-12);
    assert_eq!((1.0, 10.0), (saved[1].mix_gain, saved[1].mix_boost), "what is above 100 % is kept apart");
    assert!(!saved[2].active, "tonight does not rewrite legacy flags");
    let view = setup.desk.view();
    assert_eq!((0.46, 10.0), (view.input.players[0].mix_gain, view.input.players[1].mix_gain));
    assert!((view.input.players[0].input_gain_db - 6.5).abs() < 0.001);
    assert!((view.input.players[0].gate_db + 45.0).abs() < 0.001);
    assert!(setup.desk.set_active(9, true).is_err());
}

#[test]
fn each_player_has_a_difficulty_easy_until_one_is_chosen() {
    let setup = setup();
    let shown = || setup.desk.view().input.players.iter().map(|p| p.difficulty).collect::<Vec<_>>();
    assert_eq!([Difficulty::Easy; 4], shown()[..]);
    setup.desk.set_difficulty(2, Difficulty::Hard).unwrap();
    assert_eq!([Difficulty::Easy, Difficulty::Hard, Difficulty::Easy, Difficulty::Easy], shown()[..]);
    assert_eq!((None, Some(Difficulty::Hard)), (setup.saved()[0].difficulty, setup.saved()[1].difficulty));

    setup.desk.set_song_runs(true);
    assert!(setup.desk.set_difficulty(2, Difficulty::Easy).is_err());
    setup.desk.set_song_runs(false);
    setup.desk.set_difficulty(2, Difficulty::Easy).unwrap();
    assert_eq!(Difficulty::Easy, shown()[1]);
}

#[test]
fn a_singer_has_a_name_until_it_is_blank() {
    let setup = setup();
    setup.desk.set_singer_name(2, "  Ala   K. ").unwrap();
    assert_eq!("Ala K.", setup.desk.view().input.players[1].name);
    assert_eq!(Some("Ala K."), setup.saved()[1].singer_name.as_deref());
    setup.desk.set_singer_name(2, " ").unwrap();
    assert_eq!("Microphone 2", setup.desk.view().input.players[1].name, "nobody named: they sing as the microphone");
}

#[test]
fn a_shared_microphone_is_said_to_be_one_and_is_later() {
    let setup = setup();
    let before = setup.desk.view().input.players;
    assert_eq!((None, None), (before[0].mic_note.clone(), before[0].mic_options[0].note.clone()));
    setup.room.is_had("SingStar", InputAccess::Shared { with: "PipeWire".into() });
    let note = Some("Shared with other programs through PipeWire".to_owned());
    let now = setup.desk.view().input.players;
    assert_eq!((note.clone(), note), (now[1].mic_note.clone(), now[1].mic_options[0].note.clone()));
    assert!(!now[1].mic_blocked, "it is heard");
    assert_eq!(None, now[2].mic_note, "they have none");
    assert_eq!(before[0].mic_delay_ms + 20.0, now[0].mic_delay_ms);
    assert_eq!(now[0].mic_delay_ms, setup.desk.mic_delay_ms(1), "the score knows it");
}

#[test]
fn a_microphone_in_use_is_told_and_heard_once_it_is_free() {
    let setup = setup();
    setup.room.is_had("SingStar", InputAccess::InUse { by: Some("zoom".into()) });
    setup.desk.start(&[1, 2]);
    let notices = setup.notices();
    assert_eq!(["Microphone taken"], notices.iter().map(|n| n.title.as_str()).collect::<Vec<_>>()[..]);
    let detail = "Microphone 1 (SingStar, Left), Microphone 2 (SingStar, Right): In use by zoom. Close that program; the mic connects by itself.";
    assert_eq!(detail, notices[0].detail);
    let player = setup.desk.view().input.players.remove(0);
    assert_eq!((Some("In use by zoom".to_owned()), true), (player.mic_note, player.mic_blocked));

    setup.room.is_had("SingStar", InputAccess::Direct);
    until("it is open", || setup.room.open().contains(&"SingStar".to_owned()));
}

#[test]
fn a_tested_microphone_shows_its_note_and_is_heard() {
    let setup = setup();
    setup.room.sing("SingStar", tone);
    setup.desk.test_mics(&[1]);
    assert_eq!(["Built-in", "SingStar"], setup.room.open()[..]);
    let mut last = vec![];
    until("the note", || {
        setup.desk.pump();
        let mut meters = setup.take().into_iter().filter_map(|e| if let DeskEvent::Meters(m) = e { Some(m) } else { None });
        last = meters.next_back().unwrap_or_default();
        last.first().is_some_and(|m| m.midi_note == Some(57.0))
    });
    assert_eq!(1, last.len(), "only the one that is tested");
    assert!(last[0].level > 0.05 && !last[0].gated);
    until("the voice on the speaker", || setup.room.loudness(50) > 0.05);
    setup.desk.set_mix_muted(1, true).unwrap();
    std::thread::sleep(Duration::from_millis(150));
    assert!(setup.room.loudness(50) > 0.05, "muted is for songs only");
    assert!(setup.desk.view().input.players[0].open);
    setup.desk.stop_tests();
    assert!(setup.room.open().is_empty());
}

#[test]
fn a_song_has_its_singers_microphones() {
    let setup = setup();
    setup.room.sing("SingStar", tone);
    setup.desk.set_mix_muted(1, true).unwrap();
    setup.desk.set_mix_muted(2, true).unwrap();
    setup.desk.test_mics(&[1]);
    setup.desk.start(&[1, 2]);
    let mut readings = vec![];
    until("both notes", || {
        setup.desk.read(&mut readings);
        readings.len() == 2 && readings.iter().all(|r| r.midi_note == 57.0 && r.level > 0.0)
    });
    assert_eq!(["SingStar"], setup.room.open()[..], "one stream for both, and no output while both are muted");
    setup.desk.test_mics(&[]);
    assert_eq!(1, setup.room.open().len(), "closing the panel does not touch a song");
    assert!(setup.desk.calibrate(1).is_err());
    setup.desk.stop();
    assert!(setup.room.open().is_empty());
    setup.desk.read(&mut readings);
    assert!(readings.is_empty());
}

/// Pumps until there are notices.
fn next_notices(setup: &Setup) -> Vec<Notice> {
    let mut notices = vec![];
    until("a notice", || {
        setup.desk.pump();
        notices.extend(setup.notices());
        !notices.is_empty()
    });
    notices
}

const WHO: &str = "Microphone 1 (SingStar, Left), Microphone 2 (SingStar, Right)";

#[test]
fn a_microphone_that_drops_out_stays_assigned_and_is_tested_again_when_it_is_back() {
    let setup = setup();
    setup.room.sing("SingStar", tone);
    setup.desk.test_mics(&[1, 2]);
    setup.take();
    setup.room.unplug("SingStar");
    let gone = next_notices(&setup);
    assert_eq!((1, NoticeKind::Warning, "Microphone disconnected"), (gone.len(), gone[0].kind, gone[0].title.as_str()));
    assert_eq!(format!("{WHO} — stays assigned and connects again by itself when it is back."), gone[0].detail);
    assert_eq!(None, gone[0].action, "nothing to do about it");
    assert!(gone[0].during_song, "it changes the singing now: also told while a song runs");
    assert!(setup.saved()[..2].iter().all(|p| p.mic.is_some()));
    let player = &setup.desk.view().input.players[0];
    assert!(!player.open && player.mic.is_some());
    assert_eq!(Some("SingStar — Left (not connected)"), player.mic_options.last().map(|o| o.label.as_str()));

    setup.room.plug_in_again("SingStar");
    let back = next_notices(&setup);
    assert_eq!((1, NoticeKind::Info, "Microphone back"), (back.len(), back[0].kind, back[0].title.as_str()));
    assert_eq!(WHO, back[0].detail);
    assert!(back[0].during_song);
    until("it is heard", || {
        setup.desk.pump();
        setup.take().iter().any(|e| matches!(e, DeskEvent::Meters(m) if m.len() == 2 && m[0].level > 0.1))
    });
    assert!(setup.desk.view().input.players[0].mic_options.iter().all(|o| !o.label.contains("not connected")));
}

#[test]
fn in_a_song_its_singers_are_silent_until_it_is_back() {
    let setup = setup();
    setup.desk.set_mic(3, Some(Mic { device_id: "Headset".into(), side: Side::Mono })).unwrap();
    setup.room.sing("SingStar", tone);
    setup.room.sing("Headset", tone);
    setup.desk.start(&[1, 3]);
    let notes = |setup: &Setup| {
        let mut readings = vec![];
        setup.desk.read(&mut readings);
        readings.iter().map(|r| (r.player_id, r.midi_note)).collect::<Vec<_>>()
    };
    until("both are heard", || notes(&setup) == [(1, 57.0), (3, 57.0)]);
    setup.take();
    setup.room.unplug("SingStar");
    assert_eq!("Microphone disconnected", next_notices(&setup)[0].title);
    until("player 1 is silent and the other one is not", || notes(&setup) == [(1, -1.0), (3, 57.0)]);
    assert_eq!(1, setup.room.open().iter().filter(|id| *id == "Headset").count());
    setup.room.plug_in_again("SingStar");
    until("both are heard again", || notes(&setup) == [(1, 57.0), (3, 57.0)]);
}

#[test]
fn a_song_starts_without_a_microphone_that_is_away() {
    let setup = setup();
    setup.room.unplug("SingStar");
    setup.desk.refresh_devices().unwrap();
    setup.take();
    setup.desk.start(&[1]);
    let notices = setup.notices();
    assert_eq!((1, "Microphone not found", true), (notices.len(), notices[0].title.as_str(), notices[0].during_song));
    setup.room.plug_in_again("SingStar");
    assert_eq!("Microphone back", next_notices(&setup)[0].title);
    until("its stream is open", || setup.room.open().contains(&"SingStar".to_owned()));
}

#[test]
fn one_that_does_not_answer_stays_assigned() {
    let setup = setup();
    setup.room.does_not_answer("SingStar");
    setup.desk.start(&[1]);
    let notices = setup.notices();
    assert_eq!(("Mic doesn't answer", true), (notices[0].title.as_str(), notices[0].during_song));
    assert!(notices[0].detail.contains("the song plays without it"), "{}", notices[0].detail);
    assert!(setup.saved()[0].mic.is_some());
}

#[test]
fn what_is_plugged_in_is_offered_and_what_is_gone_is_told() {
    let setup = setup();
    setup.room.plug_in(mic("New one", 1));
    setup.room.unplug("SingStar");
    setup.desk.refresh_devices().unwrap();
    let titles: Vec<String> = setup.notices().into_iter().map(|n| n.title.into()).collect();
    assert_eq!(["Microphone disconnected", "Microphone connected"], titles[..]);
    assert!(setup.desk.view().input.players[0].mic.is_some());

    let absent = PlayerConfig { mic: Some(MicBinding::new("Lost", MicChannelSide::Mono)), ..PlayerConfig::new(1) };
    let setup = setup_with(vec![absent, PlayerConfig::new(2), PlayerConfig::new(3), PlayerConfig::new(4)], |_, _| {});
    let view = setup.desk.view();
    assert_eq!(Some("Lost — Mono (not connected)"), view.input.players[0].mic_options.last().map(|o| o.label.as_str()));
    setup.desk.warn_missing_mics();
    let notices = setup.notices();
    assert_eq!((1, "Microphone not found", true), (notices.len(), notices[0].title.as_str(), notices[0].during_song));
    assert!(setup.saved()[0].mic.is_some());
}

#[test]
fn devices_are_not_read_again_while_a_microphone_is_open() {
    let setup = setup();
    setup.desk.test_mics(&[1]);
    assert!(setup.desk.refresh_devices().is_err());
}

#[test]
fn another_speaker_asks_for_calibration() {
    let setup = setup();
    setup.desk.test_mics(&[1]);
    setup.take();
    setup.desk.choose_output(Channel::Game, "pipewire/JBL|0").unwrap();
    let notices = setup.notices();
    assert_eq!((NoticeKind::Warning, "Mics not calibrated for JBL"), (notices[0].kind, notices[0].title.as_str()));
    assert!(notices[0].detail.starts_with("Microphone 1, Microphone 2 —"), "{}", notices[0].detail);
    assert_eq!(Some(NoticeAction::Calibrate), notices[0].action);
    // The page makes it again in the language of the moment
    let title = &notices[0].title;
    assert_eq!((Some("calibration.needed"), &[SaidArg::Text("JBL".into())][..]), (title.key.as_deref(), &title.args[..]));
    assert_eq!(["JBL", "SingStar"], setup.room.open()[..], "the test is heard there now");
    assert_eq!("pipewire/JBL", setup.boxes.plays(Channel::Game).unwrap().mpv_device_id);
    assert_eq!("pipewire/JBL", OutputsDocument::load(&setup.store()).game.mpv_device_id);
    setup.desk.set_volume(Channel::Game, 0.25).unwrap();
    assert_eq!(0.25, setup.boxes.plays(Channel::Game).unwrap().gain);
    assert!(setup.desk.choose_output(Channel::Game, "nonsense").is_err());
}

#[test]
fn an_unplugged_game_speaker_stops_the_song() {
    let setup = setup();
    setup.desk.choose_output(Channel::Game, "pipewire/JBL|0").unwrap();
    setup.take();
    setup.boxes.there.lock().unwrap().retain(|s| s.name != "JBL");
    setup.desk.look_at_speakers();
    let events = setup.take();
    assert!(events.contains(&DeskEvent::GameOutputLost("JBL".into())), "{events:?}");
    assert_eq!("pipewire/Built-in", setup.boxes.plays(Channel::Game).unwrap().mpv_device_id);
    assert_eq!("pipewire/JBL", OutputsDocument::load(&setup.store()).game.mpv_device_id, "the host's choice is kept");
    let game = setup.desk.view().output.game;
    assert_eq!(("pipewire/JBL|0", "pipewire/Built-in|0"), (game.key.as_str(), game.playing_key.as_str()));
    assert_eq!(Some("JBL is not connected: Built-in plays until it is back.".into()), game.note);
}

#[test]
fn calibrating_measures_the_way_through_the_room() {
    let setup = setup();
    setup.room.microphones_hear_the_speakers_after(150.0);
    setup.desk.set_latency_ms(100.0).unwrap();
    setup.desk.test_mics(&[2]);
    setup.desk.calibrate_with(1, LatencyTest { trials: 1, ..Default::default() }).unwrap();
    let player = &setup.desk.view().input.players[0];
    assert!(player.calibrated);
    // The way, the output's buffer, and the pitch analysis.
    assert!((80.0..200.0).contains(&player.mic_delay_ms), "{} ms", player.mic_delay_ms);
    assert_eq!(player.mic_delay_ms, setup.desk.mic_delay_ms(1));
    assert_eq!(100.0, setup.desk.output_latency_ms());
    let total = setup.saved()[0].calibrations["pipewire/Built-in|0"];
    assert_eq!(player.mic_delay_ms + 100.0, total);
    let calibration = setup.desk.view().input.calibration.unwrap();
    assert!(!calibration.running && calibration.trials_ms.len() == 1, "{calibration:?}");
    assert!(setup.desk.view().input.players[1].open, "the test goes on");
    let round_trip = setup.desk.round_trip_ms(&MicBinding::new("SingStar", MicChannelSide::Left));
    assert_eq!(total, round_trip);
}

/// What is saved is the way from the device itself, so that it is right whichever way the microphone comes the next time.
#[test]
fn calibrating_a_shared_microphone_leaves_out_what_sharing_costs() {
    let setup = setup();
    setup.room.is_had("SingStar", InputAccess::Shared { with: "PipeWire".into() });
    setup.room.microphones_hear_the_speakers_after(150.0);
    setup.desk.set_latency_ms(100.0).unwrap();
    setup.desk.calibrate_with(1, LatencyTest { trials: 1, ..Default::default() }).unwrap();
    let total = setup.saved()[0].calibrations["pipewire/Built-in|0"];
    let measured = setup.desk.view().input.calibration.unwrap().trials_ms[0];
    assert_eq!(measured.round(), total + 20.0);
    assert_eq!(total + 20.0, setup.desk.mic_delay_ms(1) + 100.0);
}

#[test]
fn a_deaf_calibration_says_why_and_can_be_stopped() {
    let setup = setup();
    let why = setup.desk.calibrate_with(1, LatencyTest { trials: 1, ..Default::default() }).unwrap_err();
    assert!(why.contains("not recognised"), "{why}");
    assert_eq!(why, setup.desk.view().input.calibration.unwrap().text);
    assert_eq!(Err("Bind a mic to calibrate".into()), setup.desk.calibrate(3));
    std::thread::scope(|scope| {
        let test = scope.spawn(|| setup.desk.calibrate(1));
        until("it runs", || setup.desk.view().input.calibration.is_some_and(|c| c.running));
        assert!(setup.desk.calibrate(2).is_err(), "one at a time");
        std::thread::sleep(Duration::from_millis(100));
        setup.desk.stop_calibration();
        test.join().unwrap().unwrap();
    });
    assert_eq!(None, setup.desk.view().input.calibration);
    assert!(setup.room.open().is_empty());
}

#[test]
fn the_sync_test_runs_until_a_song_does() {
    let setup = setup();
    setup.desk.set_latency_ms(70.0).unwrap();
    setup.desk.start_sync_test().unwrap();
    let mut first = None;
    until("the first click", || {
        setup.desk.pump();
        for event in setup.take() {
            if let DeskEvent::SyncTest(Some(test)) = event {
                assert_eq!(70.0, test.latency_ms);
                first = test.first_click_core_sec.or(first);
            }
        }
        first.is_some()
    });
    assert!((first.unwrap() - uk_app::core_now_sec()).abs() < 2.0);
    until("a click", || setup.room.loudness(500) > 0.05);
    setup.desk.choose_output(Channel::Game, "pipewire/JBL|0").unwrap();
    assert_eq!(["JBL"], setup.room.open()[..], "it moves with the output");
    setup.desk.set_song_runs(true);
    assert!(setup.room.open().is_empty());
    assert_eq!(1, setup.take().iter().filter(|e| **e == DeskEvent::SyncTest(None)).count().min(1));
    assert!(setup.desk.view().output.sync_test_blocked.is_some());
    assert!(setup.desk.start_sync_test().unwrap_err().contains("song"));
}

/// The same singer with GAIN far down: scored, and about 3 % of the voice on the speaker.
#[test]
fn a_microphone_that_is_scored_and_not_heard_is_told() {
    let setup = setup();
    setup.room.sing("SingStar", tone);
    setup.desk.set_input_gain_db(1, -30.0).unwrap();
    setup.desk.set_gate_db(1, -60.0).unwrap();
    let hint = |setup: &Setup| {
        setup.desk.pump();
        let mut meters =
            setup.take().into_iter().filter_map(|e| if let DeskEvent::Meters(m) = e { m.first().copied() } else { None });
        meters.next_back().map(|m| m.quiet)
    };
    setup.desk.start(&[1]);
    until("the hint", || hint(&setup) == Some(QuietMicHint::RaiseMix));
    assert!(setup.room.loudness(50) < 0.01);
    setup.desk.set_mix_muted(1, true).unwrap();
    until("muted is meant to be silent", || hint(&setup) == Some(QuietMicHint::None));
    setup.desk.set_mix_muted(1, false).unwrap();
    until("the hint again", || hint(&setup) == Some(QuietMicHint::RaiseMix));
    setup.desk.set_mix_gain(1, 10.0).unwrap();
    until("loud enough", || hint(&setup) == Some(QuietMicHint::None));
    until("the voice on the speaker", || setup.room.loudness(50) > 0.05);
}

#[test]
fn between_songs_every_usable_microphone_listens_for_voices_without_the_monitor() {
    let players = vec![
        PlayerConfig { mic: Some(MicBinding::new("SingStar", MicChannelSide::Left)), active: true, ..PlayerConfig::new(1) },
        PlayerConfig { mic: Some(MicBinding::new("Headset", MicChannelSide::Mono)), active: true, ..PlayerConfig::new(2) },
        PlayerConfig { mic: Some(MicBinding::new("SingStar", MicChannelSide::Right)), active: false, ..PlayerConfig::new(3) },
        PlayerConfig::new(4),
    ];
    let setup = setup_with(players, |_, _| {});
    setup.room.sing("Headset", tone);
    assert!(setup.room.open().is_empty(), "nothing until the app wants it");
    setup.desk.set_listening(true);
    assert_eq!(setup.desk.usable_mics(), [1, 2, 3], "old active flag is ignored");
    assert_eq!(["Headset", "SingStar"], setup.room.open()[..], "no output: nobody hears themselves between songs");
    let mut voices = vec![];
    until("a voice held in the headset", || {
        setup.desk.pump();
        voices.extend(setup.take().into_iter().filter_map(|e| if let DeskEvent::Voice(v) = e { Some(v) } else { None }));
        voices.iter().any(|v| v.player_id() == 2 && v.is_held())
    });
    assert!(voices.iter().all(|v| v.player_id() == 2), "the silent one says nothing");

    // A song has them, and gives them back
    setup.desk.set_song_runs(true);
    setup.desk.start(&[2]);
    assert!(setup.room.open().contains(&"Headset".to_owned()) && !setup.room.open().contains(&"SingStar".to_owned()));
    setup.desk.stop();
    setup.desk.set_song_runs(false);
    assert_eq!(["Headset", "SingStar"], setup.room.open()[..], "the monitor stops after the song");

    // A test too
    setup.desk.test_mics(&[1]);
    assert!(setup.room.open().contains(&"Built-in".to_owned()), "a test is heard");
    setup.desk.test_mics(&[]);
    assert_eq!(["Headset", "SingStar"], setup.room.open()[..]);

    setup.desk.set_active(1, false).unwrap();
    setup.desk.set_active(3, false).unwrap();
    assert_eq!(["Headset"], setup.room.open()[..]);
    setup.desk.set_listening(false);
    assert!(setup.room.open().is_empty());
}

#[test]
fn a_connected_microphone_is_usable_also_while_nobody_listens() {
    let device =
        |id, name: &str| PlayerConfig { mic: Some(MicBinding::new(name, MicChannelSide::Mono)), ..PlayerConfig::new(id) };
    let players = vec![device(1, "Headset"), device(2, "Wireless"), device(3, "Broken"), device(4, "Elsewhere")];
    let setup = setup_with(players, |room, _| {
        room.plug_in(mic("Wireless", 1));
        room.plug_in(mic("Broken", 1));
        room.does_not_answer("Broken");
    });
    let desk = &setup.desk;
    let is = |what: &str, usable: &[i32]| {
        until(what, || {
            desk.pump();
            desk.usable_mics() == usable
        })
    };
    // On the TV: what opened
    desk.set_listening(true);
    is("listening", &[1, 2]);
    // The Workshop on the TV: closed, and still there for a phone
    desk.set_listening(false);
    assert!(setup.room.open().is_empty());
    assert_eq!(desk.usable_mics(), [1, 2], "neither the one that did not open nor the one that is not plugged in");
    assert_eq!(desk.floor_players().iter().map(|p| p.active).collect::<Vec<_>>(), [true, true, false, false]);

    desk.set_active(1, false).unwrap();
    assert_eq!(desk.usable_mics(), [2], "switched off for tonight");
    desk.set_active(1, true).unwrap();
    assert_eq!(desk.usable_mics(), [1, 2]);
    // No stream is open that could tell: the list of devices is read again, as the watch does every few seconds
    setup.room.unplug("Wireless");
    desk.refresh_devices().unwrap();
    assert_eq!(desk.usable_mics(), [1], "the unplugged one is gone");
    setup.room.plug_in_again("Wireless");
    desk.refresh_devices().unwrap();
    assert_eq!(desk.usable_mics(), [1, 2], "it is back");

    // A song started from there has them, and they stay usable after it
    desk.set_song_runs(true);
    desk.start(&[1, 2]);
    assert_eq!(["Built-in", "Headset", "Wireless"], setup.room.open()[..], "both, and the speaker they hear themselves on");
    desk.stop();
    desk.set_song_runs(false);
    assert!(setup.room.open().is_empty());
    assert_eq!(desk.usable_mics(), [1, 2]);
}

#[test]
fn old_two_player_limit_does_not_close_channels_after_a_test() {
    let players = (1..=4)
        .map(|id| {
            let device = if id <= 2 { "SingStar" } else { "Wireless" };
            let side = if id % 2 == 1 { MicChannelSide::Left } else { MicChannelSide::Right };
            PlayerConfig { mic: Some(MicBinding::new(device, side)), active: id <= 2, ..PlayerConfig::new(id) }
        })
        .collect();
    let setup = setup_with(players, |room, _| room.plug_in(mic("Wireless", 2)));
    let desk = &setup.desk;
    desk.set_listening(true);
    desk.test_mics(&[1, 2, 3, 4]);
    desk.stop_tests();
    assert_eq!(desk.usable_mics(), [1, 2, 3, 4]);
    let planned = || {
        let mut floor = uk_app::floor::Floor::default();
        floor.set_usable(&desk.usable_mics());
        floor.prepare(1, vec![], 1);
        floor.view().lanes.into_iter().filter_map(|take| take.mic).collect::<Vec<_>>()
    };
    assert_eq!(planned(), [1, 2, 3, 4]);
    setup.room.unplug("Wireless");
    until("the unplugged receiver leaves the plan", || {
        desk.pump();
        planned() == [1, 2]
    });
    assert!(desk.floor_players()[2..].iter().all(|p| !p.active && p.mic.is_some()));
    assert!(!setup.saved()[2].active);
}

#[test]
fn testing_is_silent_until_a_tested_microphone_is_chosen() {
    let setup = setup();
    setup.desk.testing(&[1, 2], true);
    assert_eq!(["SingStar"], setup.room.open()[..]);
    assert!(setup.desk.set_heard(Some(3)).is_err());
    setup.desk.set_heard(Some(2)).unwrap();
    assert_eq!(["Built-in", "SingStar"], setup.room.open()[..]);
    setup.desk.testing(&[1], true);
    assert_eq!(None, setup.desk.heard_id());
    assert_eq!(["SingStar"], setup.room.open()[..]);
}

#[test]
fn room_and_tv_edit_the_same_mic() {
    use uk_songbook::room::Value;
    let setup = setup();
    setup.desk.change_mic_setting("1.room_mark", Value::Text("ring".into())).unwrap();
    setup.desk.change_mic_setting("1.room_mic_name", Value::Text(" Mic A ".into())).unwrap();
    setup.desk.change_mic_setting("1.room_delay", Value::Step(130)).unwrap();
    assert_eq!(setup.saved()[0].mic_name.as_deref(), Some("Mic A"));
    assert_eq!(setup.saved()[0].mark, uk_core::players::MicMark::Ring);
    assert_eq!(setup.desk.view().input.players[0].mic_delay_ms, 130.);
}

/// Four microphones on two dongles, as many households have.
fn four_microphones() -> Setup {
    let side = |id| if id % 2 == 1 { MicChannelSide::Left } else { MicChannelSide::Right };
    let mic_of = |id: i32| MicBinding::new(if id <= 2 { "SingStar" } else { "Second" }, side(id));
    let players = (1..=4).map(|id| PlayerConfig { mic: Some(mic_of(id)), ..PlayerConfig::new(id) }).collect();
    setup_with(players, |room, _| {
        room.plug_in(mic("Second", 2));
        room.plug_in(mic("Third", 2));
        room.plug_in(mic("Fourth", 2));
    })
}

fn ids(setup: &Setup) -> Vec<i32> {
    setup.desk.view().input.players.iter().map(|player| player.id).collect()
}

#[test]
fn a_fifth_microphone_is_offered_once_all_four_are_set_up() {
    let setup = setup();
    assert!(!setup.desk.view().input.can_add_player);
    assert!(setup.desk.add_player().is_err());
    assert_eq!(ids(&setup), [1, 2, 3, 4]);

    let setup = four_microphones();
    assert!(setup.desk.view().input.can_add_player);
    for id in 5..=8 {
        assert_eq!(setup.desk.add_player(), Ok(id));
        assert!(!setup.desk.view().input.can_add_player, "one at a time");
        let mic = Mic {
            device_id: if id <= 6 { "Third" } else { "Fourth" }.into(),
            side: if id % 2 == 1 { Side::Left } else { Side::Right },
        };
        setup.desk.set_mic(id, Some(mic)).unwrap();
    }
    assert_eq!(setup.desk.add_player().unwrap_err(), "There is room for eight microphones.");
    assert_eq!(setup.saved().len(), 8);
    let colors: Vec<String> = setup.desk.view().input.players.into_iter().map(|player| player.color).collect();
    assert_eq!(colors, ["blue", "red", "green", "yellow", "purple", "orange", "teal", "white"]);
    assert_eq!(setup.desk.usable_mics(), (1..=8).collect::<Vec<_>>(), "all can sing");

    for device in ["SingStar", "Second", "Third", "Fourth"] {
        setup.room.sing(device, tone);
    }
    setup.desk.start(&(1..=8).collect::<Vec<_>>());
    let mut readings = vec![];
    until("all eight notes", || {
        setup.desk.read(&mut readings);
        readings.len() == 8 && readings.iter().all(|r| r.midi_note == 57.0)
    });
    assert!(setup.desk.remove_player(8).is_err(), "not during a song");
    setup.desk.stop();
}

#[test]
fn an_added_microphone_can_go_again_and_its_number_is_free() {
    let setup = four_microphones();
    setup.desk.add_player().unwrap();
    setup.desk.set_mic(5, Some(Mic { device_id: "Third".into(), side: Side::Left })).unwrap();
    setup.desk.add_player().unwrap();
    setup.desk.set_mic(6, Some(Mic { device_id: "Third".into(), side: Side::Right })).unwrap();
    assert!(setup.desk.remove_player(4).is_err(), "the first four stay");
    assert!(setup.desk.remove_player(7).is_err());
    setup.take();
    setup.desk.remove_player(5).unwrap();
    assert!(setup.take().contains(&DeskEvent::PlayersChanged));
    assert_eq!(ids(&setup), [1, 2, 3, 4, 6]);
    assert_eq!(setup.saved().iter().map(|p| p.id).collect::<Vec<_>>(), [1, 2, 3, 4, 6]);
    assert_eq!(setup.desk.add_player(), Ok(5));
    assert_eq!(ids(&setup), [1, 2, 3, 4, 5, 6]);
    assert_eq!(setup.desk.view().input.players[4].mic, None);
}

#[test]
fn all_microphones_are_calibrated_one_after_the_other() {
    let setup = setup();
    setup.room.microphones_hear_the_speakers_after(150.0);
    let test = LatencyTest { trials: 1, ..Default::default() };
    setup.take();
    let steps = std::thread::scope(|scope| {
        let all = scope.spawn(|| setup.desk.calibrate_all_with(test));
        let mut steps = vec![];
        while !all.is_finished() {
            let step = setup.desk.view().input.calibration.and_then(|c| Some((c.player_id, c.step?.at, c.step?.of)));
            if step.is_some() && steps.last() != step.as_ref() {
                steps.extend(step);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        all.join().unwrap().unwrap();
        steps
    });
    assert_eq!(steps, [(1, 1, 2), (2, 2, 2)], "3 and 4 have no microphone");
    assert!(setup.desk.view().input.players[..2].iter().all(|player| player.calibrated));
}

#[test]
fn calibrating_all_names_those_that_failed_and_can_be_stopped() {
    let setup = setup();
    let why = setup.desk.calibrate_all_with(LatencyTest { trials: 1, ..Default::default() }).unwrap_err();
    let lines: Vec<&str> = why.lines().collect();
    assert_eq!(lines.len(), 2, "one that fails does not hold up the next: {why}");
    assert!(lines[0].starts_with("Microphone 1: ") && lines[1].starts_with("Microphone 2: "), "{why}");

    std::thread::scope(|scope| {
        let all = scope.spawn(|| setup.desk.calibrate_all());
        until("it runs", || setup.desk.view().input.calibration.is_some_and(|c| c.running));
        std::thread::sleep(Duration::from_millis(100));
        setup.desk.stop_calibration();
        all.join().unwrap().unwrap();
    });
    assert_eq!(None, setup.desk.view().input.calibration, "the second did not begin");
    assert!(setup.room.open().is_empty());
}

#[test]
fn guided_check_uses_real_peaks_and_only_saves_on_confirmation() {
    use uk_songbook::room::{CheckReply, MicCheck::*};
    let setup = setup();
    setup.room.sing("SingStar", tone);
    setup.desk.set_listening(true);
    let check = |r| setup.desk.mic_check(r);
    let before = setup.saved();
    let CheckReply::Started { token, .. } = check(Begin { id: 1 }).unwrap() else { panic!() };
    assert!(check(Begin { id: 2 }).is_err());
    until(
        "a peak before gain",
        || matches!(check(Sample { token }), Ok(CheckReply::Reading { peak, .. }) if (0.18..0.21).contains(&peak)),
    );
    assert!(check(Save { token, db: 5., measured: true }).is_err());
    assert!(check(Save { token, db: 100., measured: false }).is_err());
    check(Cancel { token }).unwrap();
    assert!(check(Save { token, db: 5., measured: false }).is_err());
    assert_eq!(before, setup.saved());
    let CheckReply::Started { token, .. } = check(Begin { id: 2 }).unwrap() else { panic!() };
    check(Save { token, db: 0., measured: false }).unwrap();
    assert_eq!(setup.saved()[1].input_gain, 1.);
    assert_eq!(setup.saved()[0], before[0]);
    let CheckReply::Started { token, .. } = check(Begin { id: 2 }).unwrap() else { panic!() };
    setup.desk.set_song_runs(true);
    assert!(check(Save { token, db: 5., measured: false }).is_err());
    assert!(check(Begin { id: 1 }).is_err());
    assert!(check(Measure { token, db: 5. }).is_err());
}

#[test]
fn guided_check_holds_the_measurement_until_save() {
    use uk_songbook::room::{CheckReply, MicCheck::*};
    let setup = setup();
    setup.room.microphones_hear_the_speakers_after(150.0);
    setup.desk.test_mics(&[1, 2]);
    let before = setup.saved();
    let check = |r| setup.desk.mic_check(r);
    let CheckReply::Started { token, .. } = check(Begin { id: 1 }).unwrap() else { panic!() };
    let CheckReply::Measured { delay_ms } = check(Measure { token, db: -3. }).unwrap() else { panic!() };
    assert_eq!(before, setup.saved());
    check(Save { token, db: -3., measured: true }).unwrap();
    assert_eq!(setup.desk.mic_delay_ms(1), delay_ms);
    assert!(setup.desk.view().input.players[0].calibrated);
    assert_eq!(setup.saved()[1], before[1]);
}

#[test]
fn stopping_a_guided_check_keeps_the_old_settings_and_releases_the_inputs() {
    use uk_songbook::room::{CheckReply, MicCheck::*};
    let setup = setup();
    setup.desk.test_mics(&[1, 2]);
    let before = setup.saved();
    let check = |r| setup.desk.mic_check(r);
    let CheckReply::Started { token, .. } = check(Begin { id: 1 }).unwrap() else { panic!() };
    std::thread::scope(|scope| {
        let test = scope.spawn(|| check(Measure { token, db: 2. }));
        until("listening for tones", || setup.desk.view().input.calibration.is_some_and(|c| c.running));
        assert!(check(Stop { token: token.wrapping_add(1) }).is_err());
        setup.desk.stop_tests();
        check(Stop { token }).unwrap();
        assert!(test.join().unwrap().is_err());
    });
    assert!(setup.room.open().is_empty());
    assert_eq!(before, setup.saved());
    check(Cancel { token }).unwrap();
    setup.desk.test_mics(&[1, 2]);
    let CheckReply::Started { token, .. } = check(Begin { id: 2 }).unwrap() else { panic!() };
    setup.desk.set_input_gain_db(2, 4.).unwrap();
    let changed = setup.saved();
    assert!(check(Save { token, db: 0., measured: false }).is_err());
    assert_eq!(changed, setup.saved());
}
