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

/// Standard S4 microphone rows. Add device/channel choices and test actions from the live device list.
/// Ids start with the slot and a dot. Gain steps are half dB from -40, gate whole dB from -70.
/// MIX steps 0..=100 are percentages, then half dB above unity.
pub fn microphone(player: &PlayerConfig, delay_ms: usize) -> Vec<Row> {
    let gain = ((input_gain_scale::to_db(player.input_gain) + 40.) * 2.).round() as usize;
    let gate = (20. * player.threshold.log10() + 70.).round() as usize;
    let mix = player.mix();
    let mix_step = if mix <= 1. { (100. * mix).round() as usize } else { 100 + (40. * mix.log10()).round() as usize };
    let mark = |m: MicMark| format!("{m:?}").to_lowercase();
    let mut rows = vec![
        setting("room_mic_name", Control::Text { value: player.mic_name.clone().unwrap_or_default() }),
        setting(
            "room_color",
            select(player.mic_color().key().into(), MicColor::ALL.into_iter().map(|c| c.key().to_owned()), "sofa.room_color_"),
        ),
        setting("room_mark", select(mark(player.mark), MicMark::ALL.into_iter().map(mark), "sofa.room_mark_")),
        setting("room_gain", slider(gain, (-80..=40).map(|i| format!("{:+.1} dB", i as f64 / 2.)))),
        setting("room_gate", slider(gate, (-70..=-20).map(|i| format!("{i} dB")))),
        setting(
            "room_mix",
            slider(mix_step, (0..=100).map(|i| format!("{i} %")).chain((1..=60).map(|i| format!("+{:.1} dB", i as f64 / 2.)))),
        ),
        setting("room_delay", slider(delay_ms, (0..=500).map(|i| format!("{i} ms")))),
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
