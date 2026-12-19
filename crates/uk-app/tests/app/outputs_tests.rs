use uk_app::outputs::{News, Outputs};
use uk_app::ports::Channel::{Game, Preview};
use uk_core::players::PlayerConfig;
use uk_core::timing::OutputKind;
use uk_store::documents::{ChannelOutput, OutputsDocument};

use crate::room::{Room, a_box, speaker};

fn on(id: &str) -> ChannelOutput {
    ChannelOutput { mpv_device_id: id.into(), ..Default::default() }
}

fn default_is(name: &str) -> [Option<String>; 2] {
    [None, Some(format!("pipewire/{name}"))]
}

#[test]
fn system_default_becomes_the_speaker_it_stands_for() {
    let mut outputs = Outputs::new(OutputsDocument::default());
    assert!(outputs.is_game_unknown());
    let news = outputs.look(vec![a_box("Built-in"), a_box("JBL")], default_is("JBL"));
    assert_eq!("pipewire/JBL", outputs.of(Game).mpv_device_id);
    assert_eq!("JBL", outputs.game_name());
    assert_eq!("pipewire/JBL|0", outputs.game_key());
    assert_eq!(vec![Game, Preview], news.route);
    assert!(news.notices.is_empty() && !news.game_moved, "nothing changed for the DJ: {news:?}");
}

#[test]
fn what_ultrastar_dj_saved_for_the_other_sound_server_counts() {
    let mut document = OutputsDocument { game: on("pulse/JBL"), ..Default::default() };
    document.latency_ms.insert("pulse/JBL|0".into(), 180.0);
    let mut outputs = Outputs::new(document);
    let news = outputs.look(vec![a_box("Built-in"), a_box("JBL")], default_is("Built-in"));
    assert_eq!("pipewire/JBL", outputs.of(Game).mpv_device_id);
    assert_eq!(180.0, outputs.game_latency_ms());
    assert!(news.notices.is_empty() && !news.game_moved, "{news:?}");
    let player = PlayerConfig::new(1).with_calibration("pulse/JBL|0", 300.0);
    assert_eq!((120.0, true), (outputs.mic_delay(&player).ms, outputs.mic_delay(&player).calibrated));
}

#[test]
fn an_unplugged_speaker_has_a_stand_in_and_stays_the_choice() {
    let document = OutputsDocument { game: ChannelOutput { gain: 0.4, ..on("pipewire/JBL") }, ..Default::default() };
    let mut outputs = Outputs::new(document);
    outputs.look(vec![a_box("Built-in"), a_box("JBL")], default_is("Built-in"));
    let news = outputs.look(vec![a_box("Built-in")], default_is("Built-in"));
    assert_eq!(Some("JBL".into()), news.game_lost);
    assert!(news.game_moved && news.route == [Game], "{news:?}");
    assert_eq!(1, news.notices.len(), "no second notice about the same speaker: {:?}", news.notices);
    assert_eq!("JBL — Built-in plays until it is back.", news.notices[0].detail);
    assert!(news.notices[0].during_song, "the output in use is lost: also told while a song runs");
    assert_eq!(("pipewire/Built-in", 0.4), (outputs.routed(Game).mpv_device_id.as_str(), outputs.routed(Game).gain));
    assert_eq!("pipewire/JBL", outputs.of(Game).mpv_device_id, "the choice is the DJ's");
    assert_eq!("pipewire/JBL", outputs.document().game.mpv_device_id, "and so is what is saved");
    let (key, note) = outputs.stand_in_note(Game).unwrap();
    assert_eq!(("pipewire/Built-in|0", "JBL is not connected: Built-in plays until it is back."), (key.as_str(), note.as_str()));
    assert_eq!("Built-in", outputs.game_name());
}

#[test]
fn speakers_that_come_and_go_move_nothing_and_stop_nothing() {
    let mut outputs = Outputs::new(OutputsDocument { game: on("pipewire/HDMI"), ..Default::default() });
    outputs.look(vec![a_box("HDMI"), a_box("Built-in")], default_is("HDMI"));
    outputs.look(vec![a_box("Built-in")], default_is("Built-in"));
    for (others, default) in
        [(vec!["Built-in", "check"], "check"), (vec!["Built-in"], "Built-in"), (vec!["Built-in", "BT"], "BT")]
    {
        let news = outputs.look(others.iter().map(|name| a_box(name)).collect(), default_is(default));
        assert_eq!((None, false), (news.game_lost.clone(), news.game_moved), "{others:?}: {news:?}");
        assert!(news.route.is_empty(), "{others:?}: {news:?}");
        assert_eq!("pipewire/Built-in", outputs.routed(Game).mpv_device_id);
        assert_eq!("pipewire/HDMI", outputs.of(Game).mpv_device_id);
    }
}

#[test]
fn when_the_stand_in_goes_too_the_next_one_stands_in() {
    let mut outputs = Outputs::new(OutputsDocument { game: on("pipewire/HDMI"), ..Default::default() });
    outputs.look(vec![a_box("HDMI"), a_box("Built-in"), a_box("BT")], default_is("HDMI"));
    outputs.look(vec![a_box("Built-in"), a_box("BT")], default_is("Built-in"));
    let news = outputs.look(vec![a_box("BT")], default_is("BT"));
    assert_eq!((Some("Built-in".into()), true), (news.game_lost, news.game_moved), "the song played there");
    assert_eq!("HDMI — BT plays until it is back.", news.notices[0].detail);
    assert_eq!(
        ("pipewire/BT", "pipewire/HDMI"),
        (outputs.routed(Game).mpv_device_id.as_str(), outputs.of(Game).mpv_device_id.as_str())
    );
}

#[test]
fn the_sound_servers_placeholder_is_no_speaker() {
    let mut outputs =
        Outputs::new(OutputsDocument { game: on("pipewire/HDMI"), preview: on("pipewire/HDMI"), ..Default::default() });
    outputs.look(vec![a_box("HDMI")], default_is("HDMI"));
    let news = outputs.look(vec![a_box("auto_null")], default_is("auto_null"));
    assert_eq!("HDMI — no speaker plays until it is back.", news.notices[0].detail);
    assert_eq!(vec![Game, Preview], news.route);
    let silent = outputs.routed(Game);
    assert_eq!((ChannelOutput::SYSTEM_DEFAULT, 0.0), (silent.mpv_device_id.as_str(), silent.gain), "nothing is heard");
    let (key, note) = outputs.stand_in_note(Preview).unwrap();
    assert_eq!(("", "HDMI is not connected, and no other speaker is: silent until one is."), (key.as_str(), note.as_str()));
    let room = Room::with(vec![]);
    assert!(outputs.options(&*room).iter().all(|o| !o.key.contains("auto_null")), "it is not offered either");
    assert_eq!("pipewire/HDMI", outputs.document().game.mpv_device_id);

    // A speaker comes: it stands in.
    let news = outputs.look(vec![a_box("auto_null"), a_box("Built-in")], default_is("Built-in"));
    assert_eq!(("pipewire/Built-in", 0.8), (outputs.routed(Game).mpv_device_id.as_str(), outputs.routed(Game).gain));
    assert_eq!((None, true), (news.game_lost, news.game_moved));
}

#[test]
fn back_after_silence_it_plays_again_but_after_a_stand_in_the_dj_chooses_it() {
    let mut outputs = Outputs::new(OutputsDocument { game: on("pipewire/HDMI"), ..Default::default() });
    outputs.look(vec![a_box("HDMI")], default_is("HDMI"));
    outputs.look(vec![a_box("auto_null")], default_is("auto_null"));
    let news = outputs.look(vec![a_box("HDMI")], default_is("HDMI"));
    assert_eq!(("pipewire/HDMI", None), (outputs.routed(Game).mpv_device_id.as_str(), outputs.stand_in_note(Game)));
    assert!(news.route.contains(&Game) && news.notices.is_empty(), "{news:?}");

    outputs.look(vec![a_box("Built-in")], default_is("Built-in"));
    let news = outputs.look(vec![a_box("Built-in"), a_box("HDMI")], default_is("HDMI"));
    assert_eq!("pipewire/Built-in", outputs.routed(Game).mpv_device_id, "not by itself, not yet");
    assert_eq!(["Audio output connected"], news.notices.iter().map(|n| n.title.as_str()).collect::<Vec<_>>()[..]);
    assert!(news.route.is_empty() && news.game_lost.is_none() && !news.game_moved);
    assert_eq!("HDMI is back: choose it to play there again. Until then Built-in plays.", outputs.stand_in_note(Game).unwrap().1);
    let room = Room::with(vec![speaker("Built-in"), speaker("HDMI")]);
    let news = outputs.choose(Game, "pipewire/HDMI|0", &*room).unwrap();
    assert!(news.game_moved && news.route == [Game]);
    assert_eq!(("pipewire/HDMI", None), (outputs.routed(Game).mpv_device_id.as_str(), outputs.stand_in_note(Game)));
}

#[test]
fn a_latency_set_before_the_speaker_was_known_is_kept_for_it() {
    let mut outputs = Outputs::new(OutputsDocument::default());
    outputs.set_game_latency_ms(120.0);
    outputs.look(vec![a_box("Built-in"), a_box("TV")], default_is("TV"));
    assert_eq!(("pipewire/TV|0", 120.0), (outputs.game_key(), outputs.game_latency_ms()));
    assert_eq!(1, outputs.document().latency_ms.len(), "{:?}", outputs.document().latency_ms);

    let mut document = OutputsDocument::default();
    document.latency_ms.extend([("auto|0".to_owned(), 120.0), ("pipewire/TV|0".to_owned(), 60.0)]);
    let mut outputs = Outputs::new(document);
    outputs.look(vec![a_box("TV")], default_is("TV"));
    assert_eq!(60.0, outputs.game_latency_ms(), "what was measured on the speaker itself wins");
}

#[test]
fn missing_at_the_start_is_told_but_stops_nothing() {
    let mut outputs = Outputs::new(OutputsDocument { game: on("pipewire/gone"), ..Default::default() });
    let news = outputs.look(vec![a_box("Built-in")], default_is("Built-in"));
    assert_eq!((None, 1), (news.game_lost, news.notices.len()));
    assert_eq!("pipewire/Built-in", outputs.routed(Game).mpv_device_id);
    assert_eq!("pipewire/gone", outputs.of(Game).mpv_device_id, "after a restart too");
}

#[test]
fn a_look_without_changes_says_nothing() {
    let mut outputs = Outputs::new(OutputsDocument::default());
    outputs.look(vec![a_box("A"), a_box("Screen Recorder")], default_is("A"));
    assert_eq!(News::default(), outputs.look(vec![a_box("A")], default_is("A")), "hidden ones do not count");
}

#[test]
fn each_pair_of_channels_is_a_choice() {
    let mut interface = speaker("Scarlett");
    interface.max_output_channels = 4;
    let room = Room::with(vec![speaker("Built-in"), interface]);
    let mut outputs = Outputs::new(OutputsDocument::default());
    outputs.look(vec![a_box("Built-in"), a_box("Scarlett")], default_is("Built-in"));
    let labels: Vec<String> = outputs.options(&*room).into_iter().map(|o| o.label).collect();
    assert_eq!(["Built-in (default)", "Scarlett — Ch 1–2", "Scarlett — Ch 3–4"], labels[..]);
    let news = outputs.choose(Game, "pipewire/Scarlett|2", &*room).unwrap();
    assert!(news.game_moved);
    assert_eq!((2, 4), (outputs.of(Game).channel_offset, outputs.of(Game).device_channels));
    assert_eq!(Some("Scarlett".into()), outputs.game_device(&*room));
    assert_eq!(None, outputs.choose(Game, "pipewire/none|0", &*room));
}

#[test]
fn an_unmeasured_microphone_is_estimated_by_the_kind_of_speaker() {
    let mut outputs = Outputs::new(OutputsDocument { game: on("pipewire/JBL"), ..Default::default() });
    let mut bluetooth = a_box("JBL");
    bluetooth.kind = OutputKind::Bluetooth;
    outputs.look(vec![bluetooth], default_is("JBL"));
    let delay = outputs.mic_delay(&PlayerConfig::new(1));
    assert_eq!((340.0, false), (delay.ms, delay.calibrated));
    outputs.set_game_latency_ms(2000.0);
    assert_eq!(800.0, outputs.game_latency_ms());
    assert_eq!(140.0, outputs.mic_delay(&PlayerConfig::new(1)).ms);
}
