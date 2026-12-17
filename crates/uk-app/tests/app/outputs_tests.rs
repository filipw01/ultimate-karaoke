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
fn an_unplugged_speaker_is_replaced_for_good() {
    let document = OutputsDocument { game: ChannelOutput { gain: 0.4, ..on("pipewire/JBL") }, ..Default::default() };
    let mut outputs = Outputs::new(document);
    outputs.look(vec![a_box("Built-in"), a_box("JBL")], default_is("Built-in"));
    let news = outputs.look(vec![a_box("Built-in")], default_is("Built-in"));
    assert_eq!(Some("JBL".into()), news.game_lost);
    assert!(news.game_moved);
    assert_eq!(1, news.notices.len(), "no second notice about the same speaker: {:?}", news.notices);
    assert_eq!(("pipewire/Built-in", 0.4), (outputs.of(Game).mpv_device_id.as_str(), outputs.of(Game).gain));
    let news = outputs.look(vec![a_box("Built-in"), a_box("JBL")], default_is("JBL"));
    assert_eq!("pipewire/Built-in", outputs.of(Game).mpv_device_id, "the DJ chooses it again");
    assert_eq!(["Audio output connected"], news.notices.iter().map(|n| n.title.as_str()).collect::<Vec<_>>()[..]);
    assert!(news.route.is_empty() && !news.game_moved);
}

#[test]
fn missing_at_the_start_is_told_but_stops_nothing() {
    let mut outputs = Outputs::new(OutputsDocument { game: on("pipewire/gone"), ..Default::default() });
    let news = outputs.look(vec![a_box("Built-in")], default_is("Built-in"));
    assert_eq!((None, 1), (news.game_lost, news.notices.len()));
    assert_eq!("pipewire/Built-in", outputs.of(Game).mpv_device_id);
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
