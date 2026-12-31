//! S4 settings shared with the TV. The host supplies available options and applies a single edit at a time.
//! Labels are phone translation keys. Device names, folder names and other user data are literal values.
//! Never send saved credentials or accept an arbitrary settings document or command from the network.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Page {
    Microphones,
    Sound,
    Game,
    Video,
    Songs,
    Online,
    Phones,
    Making,
    Language,
    Shortcuts,
    Log,
}

#[derive(Debug, Clone, Serialize)]
pub struct Section {
    pub page: Page,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    /// Stable within the page, including the slot number where applicable.
    pub id: String,
    pub label: String,
    pub disabled: bool,
    #[serde(flatten)]
    pub control: Control,
}

#[derive(Debug, Clone, Serialize)]
pub struct Choice {
    pub value: String,
    pub key: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Control {
    Info {
        text: String,
    },
    Text {
        value: String,
    },
    Switch {
        value: bool,
    },
    Select {
        value: String,
        choices: Vec<Choice>,
    },
    /// The phone sends an integer step index. Host formats the labels for nonlinear scales such as MIX.
    Slider {
        value: usize,
        steps: Vec<String>,
    },
    Button {
        confirm: bool,
    },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Request {
    Read,
    OpenTv,
    Change { page: Page, id: String, value: Value },
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Value {
    On(bool),
    Step(usize),
    Text(String),
    Press,
}

impl Row {
    pub fn accepts(&self, value: &Value) -> bool {
        if self.disabled {
            return false;
        }
        match (&self.control, value) {
            (Control::Switch { .. }, Value::On(_)) | (Control::Button { .. }, Value::Press) => true,
            (Control::Text { .. }, Value::Text(s)) => s.len() <= 1024,
            (Control::Select { choices, .. }, Value::Text(s)) => choices.iter().any(|choice| choice.value == *s),
            (Control::Slider { steps, .. }, Value::Step(i)) => *i < steps.len(),
            _ => false,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Refused {
    Later,
    Changed,
    Busy,
    Failed,
}

use uk_core::{
    game::{Difficulty, LyricsHiding},
    players::{MicColor, MicMark, PlayerConfig, input_gain_scale},
};

fn setting(id: &str, control: Control) -> Row {
    Row { id: id.into(), label: format!("sofa.{id}"), disabled: false, control }
}

fn slider(value: usize, steps: impl Iterator<Item = String>) -> Control {
    let steps: Vec<_> = steps.collect();
    Control::Slider { value: value.min(steps.len() - 1), steps }
}

fn select(value: String, keys: impl Iterator<Item = String>, prefix: &str) -> Control {
    Control::Select { value, choices: keys.map(|value| Choice { key: Some(format!("{prefix}{value}")), value }).collect() }
}

/// Device ids are their stable names. Include a missing selection so reopening Room cannot silently change it.
fn device(id: &str, current: &str, devices: &[String]) -> Row {
    let mut choices = Vec::new();
    if id == "room_mics_device" {
        choices.push(Choice { value: String::new(), key: Some("sofa.room_mics_no_device".into()) });
    }
    for value in devices.iter().map(String::as_str).chain([current]) {
        if !value.is_empty() && !choices.iter().any(|entry| entry.value == value) {
            choices.push(Choice { value: value.to_owned(), key: None });
        }
    }
    setting(id, Control::Select { value: current.to_owned(), choices })
}

/// Standard S4 microphone rows. The host checks device availability and channel conflicts again on save.
/// Ids start with the slot and a dot. Gain steps are half dB from -40, gate whole dB from -70.
/// MIX steps 0..=100 are percentages, then half dB above unity.
pub fn microphone(player: &PlayerConfig, delay_ms: usize, devices: &[String], off_tonight: bool, in_song: bool) -> Vec<Row> {
    let gain = ((input_gain_scale::to_db(player.input_gain) + 40.) * 2.).round() as usize;
    let gate = (20. * player.threshold.log10() + 70.).round() as usize;
    let mix = player.mix();
    let mix_step = if mix <= 1. { (100. * mix).round() as usize } else { 100 + (40. * mix.log10()).round() as usize };
    let mark = |m: MicMark| format!("{m:?}").to_lowercase();
    let current = player.mic.as_ref();
    let side = current.map(|binding| format!("{:?}", binding.channel).to_lowercase()).unwrap_or_default();
    let mut channel =
        setting("room_mics_side", select(side, ["left", "right", "mono"].into_iter().map(str::to_owned), "sofa.room_side_"));
    channel.disabled = current.is_none();
    let mut calibrate = setting("room_mics_calibrate", Control::Button { confirm: false });
    calibrate.disabled = in_song || current.is_none();
    let mut rows = vec![
        setting("room_mic_name", Control::Text { value: player.mic_name.clone().unwrap_or_default() }),
        setting(
            "room_color",
            select(player.mic_color().key().into(), MicColor::ALL.into_iter().map(|c| c.key().to_owned()), "sofa.room_color_"),
        ),
        setting("room_mark", select(mark(player.mark), MicMark::ALL.into_iter().map(mark), "sofa.room_mark_")),
        device("room_mics_device", current.map_or("", |binding| binding.device_id.as_str()), devices),
        channel,
        setting("room_gain", slider(gain, (-80..=40).map(|i| format!("{:+.1} dB", i as f64 / 2.)))),
        setting("room_gate", slider(gate, (-70..=-20).map(|i| format!("{i} dB")))),
        setting(
            "room_mix",
            slider(mix_step, (0..=100).map(|i| format!("{i} %")).chain((1..=60).map(|i| format!("+{:.1} dB", i as f64 / 2.)))),
        ),
        setting("room_delay", slider(delay_ms, (0..=500).map(|i| format!("{i} ms")))),
        calibrate,
        setting("room_mics_off_tonight", Control::Switch { value: off_tonight }),
        setting("room_mics_forget", Control::Button { confirm: true }),
    ];
    for row in &mut rows {
        row.id = format!("{}.{}", player.id, row.id)
    }
    rows
}

pub fn default_difficulty(level: Difficulty) -> Row {
    setting(
        "room_default",
        select(format!("{level:?}"), ["Easy", "Medium", "Hard"].into_iter().map(str::to_owned), "difficulty."),
    )
}

pub fn game(hiding: LyricsHiding, speed_round: bool, switches: crate::GameSwitches) -> Section {
    Section {
        page: Page::Game,
        rows: vec![
            setting("hide_notes", Control::Switch { value: switches.notes_hidden }),
            setting("hide_points", Control::Switch { value: switches.points_hidden }),
            setting("hide_words", slider(hiding.step().into(), (0..=5).map(|i| format!("sofa.hide_{i}")))),
            setting("speed_round", Control::Switch { value: speed_round }),
        ],
    }
}

/// Selected output and optional channel pair for a multichannel device.
pub fn output(selected: &str, outputs: &[String], channels: Option<(&str, &[String])>) -> Vec<Row> {
    let mut rows = vec![device("room_sound_output", selected, outputs)];
    if let Some((pair, options)) = channels {
        rows.push(device("room_sound_channels", pair, options));
    }
    rows.push(setting("room_mics_refresh", Control::Button { confirm: false }));
    rows
}

/// Volumes are slider positions in percent, in TV order.
pub fn sound(latency_ms: usize, hold_picture: bool, percent: [usize; 5]) -> Section {
    let mut rows = vec![
        setting("room_latency", slider((latency_ms + 2) / 5, (0..=160).map(|i| format!("{} ms", i * 5)))),
        setting("room_hold", Control::Switch { value: hold_picture }),
    ];
    for (id, value) in ["vol_all", "vol_music", "vol_original", "vol_voices", "room_between"].into_iter().zip(percent) {
        rows.push(setting(id, slider(value, (0..=100).map(|i| format!("{i} %")))));
    }
    Section { page: Page::Sound, rows }
}

/// TV and joined phones use the same staged microphone check. Only the server can supply a delay.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum MicCheck {
    Begin { id: i32 },
    Sample { token: u32 },
    Measure { token: u32, db: f64 },
    Stop { token: u32 },
    Save { token: u32, db: f64, measured: bool },
    Cancel { token: u32 },
}

#[derive(Debug, Serialize)]
pub struct CheckMic {
    pub id: i32,
    pub name: String,
    pub color: MicColor,
    pub mark: MicMark,
    pub device: Option<String>,
    pub side: String,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum CheckReply {
    Started { token: u32, id: i32, db: f64, output: String, mics: Vec<CheckMic>, calibrated: bool, delay_ms: f64 },
    Reading { peak: f64, trials: usize },
    Measured { delay_ms: f64 },
    Done,
}
