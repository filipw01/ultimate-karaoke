//! Linux: the capture devices the kernel has right now, from `/proc/asound`, named as PortAudio names them:
//! "&lt;card&gt;: &lt;device&gt; (hw:4,0)". PortAudio can only read its list again with no stream open; these files can be
//! read in the middle of a song, so a wireless receiver that drops out and comes back is noticed while the others sing on.

use std::collections::{HashMap, HashSet};
use std::{fs, process};

use super::names::stable_id;
use super::sound_server::is_sound_server;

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

/// Microphones the kernel has and PortAudio's list does not, or only as an output: it leaves out what it cannot open. The
/// list: names, and whether each is an input there.
pub fn not_listed(listed: &[(&str, bool)], live: &HashSet<String>) -> Vec<String> {
    let mut names: Vec<String> = live.iter().filter(|name| !listed.contains(&(name.as_str(), true))).cloned().collect();
    names.sort();
    names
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

/// Who has a microphone open now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Holder {
    Nobody,
    Us,
    SoundServer(String),
    Other(Option<String>),
}

/// By the name PortAudio gives it.
pub(super) fn holder_of(name: &str) -> Holder {
    let Some((card, device)) = card_and_device(name) else { return Holder::Nobody };
    let folder = format!("/proc/asound/card{card}/pcm{device}c");
    let subdevices = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path().join("status"));
    let status: Vec<String> = subdevices.filter_map(|path| fs::read_to_string(path).ok()).collect();
    let Some(thread) = owner_of(&status.iter().map(String::as_str).collect::<Vec<_>>()) else {
        return Holder::Nobody;
    };
    // ALSA names the thread that opened it.
    let status = fs::read_to_string(format!("/proc/{thread}/status")).unwrap_or_default();
    let process = status.lines().find_map(|l| l.strip_prefix("Tgid:")).and_then(|pid| pid.trim().parse::<u32>().ok());
    if process == Some(process::id()) {
        return Holder::Us;
    }
    let program = process.and_then(|pid| fs::read_to_string(format!("/proc/{pid}/comm")).ok());
    match program.map(|name| name.trim().to_owned()).filter(|name| !name.is_empty()) {
        Some(program) if is_sound_server(&program) => Holder::SoundServer(program),
        program => Holder::Other(program),
    }
}

/// The inputs the driver offers at most, if it says so (USB): a SingStar receiver has a setting with one and one with two.
pub(super) fn channels_of(name: &str) -> Option<usize> {
    let (card, device) = card_and_device(name)?;
    capture_channels(&fs::read_to_string(format!("/proc/asound/card{card}/stream{device}")).ok()?)
}

/// From `/proc/asound/card4/stream0`.
pub fn capture_channels(stream: &str) -> Option<usize> {
    let (_, capture) = stream.split_once("Capture:")?;
    capture.lines().filter_map(|l| l.trim().strip_prefix("Channels:")?.trim().parse().ok()).max()
}

/// From the texts of `/proc/asound/card4/pcm0c/sub*/status`: the thread that has the device open, 0 if it is not said.
/// `None`: it can be opened.
pub fn owner_of(subdevices: &[&str]) -> Option<u32> {
    if subdevices.iter().any(|status| status.trim() == "closed") {
        return None;
    }
    let owner = |status: &&str| status.lines().find_map(|l| l.strip_prefix("owner_pid")?.split_once(':')?.1.trim().parse().ok());
    subdevices.first().map(|_| subdevices.iter().find_map(owner).unwrap_or(0))
}

pub(super) fn card_and_device(name: &str) -> Option<(u32, u32)> {
    let (card, device) = hw_name(name)?.strip_prefix("hw:")?.split_once(',')?;
    Some((card.parse().ok()?, device.parse().ok()?))
}
