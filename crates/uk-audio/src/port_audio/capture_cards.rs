//! Linux: the capture devices the kernel has right now, from `/proc/asound`, named as PortAudio names them:
//! "&lt;card&gt;: &lt;device&gt; (hw:4,0)". PortAudio can only read its list again with no stream open; these files can be
//! read in the middle of a song, so a wireless receiver that drops out and comes back is noticed while the others sing on.

use std::collections::{HashMap, HashSet};
use std::fs;

use super::names::stable_id;

/// `None` where there is no ALSA.
pub(super) fn read() -> Option<HashSet<String>> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    Some(capture_names(&fs::read_to_string("/proc/asound/cards").ok()?, &fs::read_to_string("/proc/asound/pcm").ok()?))
}

/// From the texts of `/proc/asound/cards` and `/proc/asound/pcm`.
pub fn capture_names(cards: &str, pcm: &str) -> HashSet<String> {
    let cards: HashMap<u32, &str> = cards.lines().filter_map(card_of).collect();
    let devices = pcm.lines().filter_map(capture_device_of);
    devices.filter_map(|(card, device, name)| Some(format!("{}: {name} (hw:{card},{device})", cards.get(&card)?))).collect()
}

/// " 4 [Mic013027464   ]: USB-Audio - Wireless Mic #013027464": the number, and the name after the driver's.
fn card_of(line: &str) -> Option<(u32, &str)> {
    let (number, rest) = line.split_once(" [")?;
    let (_, name) = rest.split_once("]: ")?.1.split_once(" - ")?;
    Some((number.trim().parse().ok()?, name.trim()))
}

/// "04-00: USB Audio : USB Audio : capture 1": card, device, name. `None` for one that only plays.
fn capture_device_of(line: &str) -> Option<(u32, u32, &str)> {
    let (numbers, rest) = line.split_once(": ")?;
    let (card, device) = numbers.split_once('-')?;
    let mut parts = rest.split(" : ");
    let name = parts.nth(1)?.trim();
    let records = parts.any(|direction| direction.trim().starts_with("capture"));
    records.then_some((card.parse().ok()?, device.parse().ok()?, name))
}

/// ALSA's name for a device of PortAudio's list: "hw:4,0". `None` for what is not a sound card.
pub fn hw_name(name: &str) -> Option<&str> {
    let hw = name.strip_suffix(')')?.rsplit_once(" (")?.1;
    let (card, device) = hw.strip_prefix("hw:")?.split_once(',')?;
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    (is_number(card) && is_number(device)).then_some(hw)
}

/// Under which name each known microphone (id, name when last listed) is there now: its own, or one with another card
/// number, which is what a USB receiver gets when it comes back. Not guessed while two of the same name are missing.
pub fn locate<'a>(known: &[(&'a str, &str)], live: &HashSet<String>) -> HashMap<&'a str, String> {
    let is_there = |name: &str| live.contains(name);
    let mut found: HashMap<&str, String> =
        known.iter().filter(|(_, name)| is_there(name)).map(|(id, name)| (*id, (*name).to_owned())).collect();
    for (id, name) in known.iter().filter(|(_, name)| !is_there(name)) {
        let same = |other: &str| stable_id(other) == stable_id(name);
        let missing = known.iter().filter(|(_, other)| !is_there(other) && same(other)).count();
        let mut new = live.iter().filter(|other| same(other) && known.iter().all(|(_, name)| name != other));
        if let (1, Some(new), None) = (missing, new.next(), new.next()) {
            found.insert(id, new.clone());
        }
    }
    found
}
