//! Which players' microphones are plugged in. Device ids are device names (stable across re-plugging), so a mic that
//! comes back is recognised and its players keep their assignment.

use std::collections::HashSet;

use super::{MicChannelSide, PlayerConfig};
use crate::localization::text;

/// Devices that appeared / disappeared between two enumerations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceChange {
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

impl DeviceChange {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty()
    }
}

/// Players with an assigned mic whose device is not present.
pub fn missing<'a>(players: &'a [PlayerConfig], present_device_ids: &HashSet<String>) -> Vec<&'a PlayerConfig> {
    players.iter().filter(|p| p.mic.as_ref().is_some_and(|m| !present_device_ids.contains(&m.device_id))).collect()
}

/// Players whose mic is on one of `device_ids`.
pub fn on_devices<'a>(players: &'a [PlayerConfig], device_ids: &[&str]) -> Vec<&'a PlayerConfig> {
    players.iter().filter(|p| p.mic.as_ref().is_some_and(|m| device_ids.contains(&m.device_id.as_str()))).collect()
}

pub fn diff(before: &HashSet<String>, after: &HashSet<String>) -> DeviceChange {
    let only_in = |a: &HashSet<String>, b: &HashSet<String>| {
        let mut ids: Vec<String> = a.difference(b).cloned().collect();
        ids.sort();
        ids
    };
    DeviceChange { added: only_in(after, before), removed: only_in(before, after) }
}

/// "Microphone 2 (SingStar, Right)": the microphone by its name (D22), for notices, in the interface's language.
pub fn describe(player: &PlayerConfig) -> String {
    let Some(mic) = &player.mic else { return player.mic_label() };
    let side = match mic.channel {
        MicChannelSide::Left => text::get("side.left", "Left"),
        MicChannelSide::Right => text::get("side.right", "Right"),
        MicChannelSide::Mono => text::get("side.mono", "Mono (L+R)"),
    };
    format!("{} ({}, {side})", player.mic_label(), mic.device_id)
}
