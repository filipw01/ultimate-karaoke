//! Where the game and the preview are heard, how loud, and how late: Ultrastar DJ's `OutputsService`. The device names
//! come from the program that plays (libmpv), the channel counts from PortAudio; they are joined by name.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use uk_audio::{AudioBackend, AudioDevice};
use uk_core::localization::text;
use uk_core::playback::output_presence::{self, SYSTEM_DEFAULT};
use uk_core::players::PlayerConfig;
use uk_core::timing::{MicDelay, OutputKind, latency_model};
use uk_store::documents::{ChannelOutput, OutputsDocument};

use crate::Notice;
use crate::ports::{Channel, Speaker};

pub const MAX_LATENCY_MS: f64 = 800.0;

/// Things that play, but that nobody hears.
const HIDDEN: [&str; 5] = ["blackhole", "loopback", "audio recorder", "screen recorder", "stereo mix"];

/// An output to choose: a device, or a pair of channels of one with several.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OutputOption {
    /// [`ChannelOutput::key`]; to choose it.
    pub key: String,
    pub label: String,
}

/// What a look at the speakers changed.
#[derive(Debug, Default, PartialEq)]
pub struct News {
    pub notices: Vec<Notice>,
    /// Play these somewhere else from now on.
    pub route: Vec<Channel>,
    /// The game's output was unplugged: its name. A song that runs has to stop.
    pub game_lost: Option<String>,
    /// The game plays on another speaker, for which the microphones may not be calibrated.
    pub game_moved: bool,
    pub devices_changed: bool,
}

/// Where a channel plays while its chosen output is not there. Never saved: the choice is the DJ's.
#[derive(Debug, Clone, PartialEq)]
enum StandIn {
    /// No speaker a person could hear is connected: the channel is silent.
    Nothing,
    On(ChannelOutput),
}

#[derive(Debug)]
pub struct Outputs {
    /// The DJ's choices.
    document: OutputsDocument,
    /// Game, preview.
    stand_ins: [Option<StandIn>; 2],
    /// `None` until the first look: until then the choices are used as they are.
    present: Option<Vec<Speaker>>,
    /// Every speaker seen, by id: one that is unplugged keeps its name.
    seen: HashMap<String, Speaker>,
    /// The speaker the system plays on now.
    default_id: Option<String>,
    /// Key of the output the game really plays on.
    game_key: String,
}

impl Outputs {
    pub fn new(document: OutputsDocument) -> Self {
        let game_key = document.game.key();
        Self { document, stand_ins: [None, None], present: None, seen: HashMap::new(), default_id: None, game_key }
    }

    pub fn document(&self) -> &OutputsDocument {
        &self.document
    }

    pub fn of(&self, channel: Channel) -> &ChannelOutput {
        match channel {
            Channel::Game => &self.document.game,
            Channel::Preview => &self.document.preview,
        }
    }

    fn of_mut(&mut self, channel: Channel) -> &mut ChannelOutput {
        match channel {
            Channel::Game => &mut self.document.game,
            Channel::Preview => &mut self.document.preview,
        }
    }

    fn stand_in(&self, channel: Channel) -> Option<&StandIn> {
        self.stand_ins[channel as usize].as_ref()
    }

    /// What to play on: the choice, or what stands in for it, at the choice's volume.
    pub fn routed(&self, channel: Channel) -> ChannelOutput {
        let chosen = self.of(channel);
        match self.stand_in(channel) {
            None => chosen.clone(),
            Some(StandIn::On(output)) => ChannelOutput { gain: chosen.gain, ..output.clone() },
            Some(StandIn::Nothing) => ChannelOutput { gain: 0.0, ..Default::default() },
        }
    }

    /// While the choice is not played: the key of what is (empty when nothing is), and a line that says why.
    pub fn stand_in_note(&self, channel: Channel) -> Option<(String, String)> {
        let chosen = self.name_of(self.of(channel));
        let ids = self.present_ids();
        let is_back = !output_presence::is_missing(&self.of(channel).mpv_device_id, &ids);
        let note = match self.stand_in(channel)? {
            StandIn::Nothing => (
                String::new(),
                text::format(
                    "output.silent_note",
                    "{0} is not connected, and no other speaker is: silent until one is.",
                    &[chosen.into()],
                ),
            ),
            StandIn::On(output) if is_back => (
                output.key(),
                text::format(
                    "output.back_note",
                    "{0} is back: choose it to play there again. Until then {1} plays.",
                    &[chosen.into(), self.name_of(output).into()],
                ),
            ),
            StandIn::On(output) => (
                output.key(),
                text::format(
                    "output.stand_in_note",
                    "{0} is not connected: {1} plays until it is back.",
                    &[chosen.into(), self.name_of(output).into()],
                ),
            ),
        };
        Some(note)
    }

    fn present_ids(&self) -> HashSet<String> {
        self.present.iter().flatten().map(|s| s.id.clone()).collect()
    }

    /// The outputs plugged in now. `system_default`: the speaker the system plays on, as different sources report it, best
    /// first.
    pub fn look(&mut self, speakers: Vec<Speaker>, system_default: [Option<String>; 2]) -> News {
        let mut news = News::default();
        let is_speaker = |s: &Speaker| s.id != SYSTEM_DEFAULT && !is_hidden(&s.name) && !is_placeholder(&s.id);
        let speakers: Vec<Speaker> = speakers.into_iter().filter(is_speaker).collect();
        self.seen.extend(speakers.iter().map(|s| (s.id.clone(), s.clone())));
        let ids: HashSet<String> = speakers.iter().map(|s| s.id.clone()).collect();
        self.default_id = system_default.iter().flatten().find(|id| ids.contains(*id)).cloned();
        let before: Option<HashSet<String>> =
            self.present.replace(speakers).map(|speakers| speakers.into_iter().map(|s| s.id).collect());
        let played = CHANNELS.map(|channel| self.routed(channel));

        for channel in CHANNELS {
            self.recognise(channel);
        }
        if before.as_ref() != Some(&ids) {
            let mut told = vec![];
            for channel in CHANNELS {
                told.extend(self.follow(channel, &ids, &system_default, before.is_some(), &mut news));
            }
            if let Some(before) = &before {
                self.tell_of_others(before, &ids, &told, &mut news);
            }
            news.devices_changed = true;
        }
        news.route =
            CHANNELS.into_iter().zip(played).filter(|(channel, was)| self.routed(*channel) != *was).map(|(c, _)| c).collect();
        // The first look only learns the name behind "System default": nothing changed for the DJ.
        news.game_moved = self.find_game_key() && before.is_some();
        news
    }

    /// A choice learns its speaker's name; one saved under the other sound server's name gets today's id; "System default"
    /// becomes the speaker it stands for, so the list shows each speaker once.
    fn recognise(&mut self, channel: Channel) {
        let chosen = self.of(channel);
        let id = match chosen.mpv_device_id.as_str() {
            SYSTEM_DEFAULT => self.default_id.clone(),
            id => self.present.iter().flatten().find(|s| s.id == id || is_same_sink(&s.id, id)).map(|s| s.id.clone()),
        };
        let Some(speaker) = id.and_then(|id| self.seen.get(&id)).cloned() else {
            return;
        };
        let is_new = chosen.mpv_device_id != speaker.id;
        if is_new && chosen.mpv_device_id == SYSTEM_DEFAULT {
            let (old_key, pinned) = (chosen.key(), ChannelOutput { gain: chosen.gain, ..output_on(&speaker) });
            if channel == Channel::Game {
                // A LATENCY set before the speaker was known was set for it.
                let latency = &mut self.document.latency_ms;
                if let Some(ms) = latency.remove(&old_key) {
                    latency.entry(pinned.key()).or_insert(ms);
                }
            }
            *self.of_mut(channel) = pinned;
        } else if is_new || chosen.name.is_none() {
            let chosen = self.of_mut(channel);
            (chosen.mpv_device_id, chosen.name) = (speaker.id, Some(speaker.name));
        }
    }

    /// The output in use is gone, or the chosen one is not there (also at the start): the speaker the system plays on now
    /// stands in, until the chosen one is chosen again. Not "System default", which the system turns into a speaker that
    /// comes back. The choice is never overwritten. The id of the one that went, if the DJ is told.
    fn follow(
        &mut self,
        channel: Channel,
        ids: &HashSet<String>,
        system_default: &[Option<String>; 2],
        was_there: bool,
        news: &mut News,
    ) -> Option<String> {
        let chosen = self.of(channel).clone();
        let in_use = self.routed(channel);
        let in_use_lost = output_presence::is_missing(&in_use.mpv_device_id, ids);
        let chosen_is_there = !output_presence::is_missing(&chosen.mpv_device_id, ids);
        let stand_in = match (chosen_is_there, self.stand_in(channel)) {
            (true, None) => return None,
            // Back while nothing could be heard, or what stood in is gone: there is nothing else to play on.
            (true, Some(StandIn::Nothing)) => None,
            (true, Some(StandIn::On(_))) if in_use_lost => None,
            (true, Some(_)) => return None,
            (false, Some(StandIn::On(_))) if !in_use_lost => return None,
            (false, Some(StandIn::Nothing)) if ids.is_empty() => return None,
            (false, _) => Some(self.stand_in_for(&chosen.mpv_device_id, ids, system_default)),
        };
        let detail = match &stand_in {
            Some(StandIn::On(output)) => stands_in(&self.name_of(&chosen), &self.name_of(output)),
            Some(StandIn::Nothing) => stands_in(&self.name_of(&chosen), &text::get("output.no_speaker", "no speaker")),
            None => text::format(
                "output.chosen_again_detail",
                "{0} — {1} plays again.",
                &[self.name_of(&in_use).into(), self.name_of(&chosen).into()],
            ),
        };
        self.stand_ins[channel as usize] = stand_in;
        if !in_use_lost && chosen_is_there {
            return None;
        }
        log::warn!("{channel:?} output {}: {detail}", in_use.mpv_device_id);
        news.notices.push(Notice::warning(
            text::format("output.not_connected", "{0} output not connected", &[label_of(channel).into()]),
            detail,
        )
        .during_song());
        if channel == Channel::Game && was_there && in_use_lost {
            news.game_lost = Some(self.name_of(&in_use));
        }
        Some(in_use.mpv_device_id)
    }

    fn stand_in_for(&self, lost: &str, ids: &HashSet<String>, system_default: &[Option<String>; 2]) -> StandIn {
        if ids.is_empty() {
            return StandIn::Nothing;
        }
        let id = output_presence::replacement(lost, ids, system_default.iter().map(Option::as_deref));
        StandIn::On(self.seen.get(id).filter(|_| id != SYSTEM_DEFAULT).map(output_on).unwrap_or_default())
    }

    /// A hint for every other speaker that came or went. `told`: those there is a warning about already.
    fn tell_of_others(&self, before: &HashSet<String>, now: &HashSet<String>, told: &[String], news: &mut News) {
        let in_use = CHANNELS.map(|channel| self.routed(channel).mpv_device_id);
        let names = |a: &HashSet<String>, b: &HashSet<String>| {
            let others = a.difference(b).filter(|id| !in_use.contains(id) && !told.contains(id));
            let mut names: Vec<String> = others.map(|id| self.seen.get(id).map_or(id, |s| &s.name).clone()).collect();
            names.sort();
            names
        };
        for name in names(now, before) {
            let detail = text::format("output.new_detail", "{0} — choose it under Audio Output.", &[name.into()]);
            news.notices.push(Notice::info(text::get("output.new", "Audio output connected"), detail));
        }
        for name in names(before, now) {
            news.notices.push(Notice::info(text::get("output.gone", "Audio output disconnected"), name));
        }
    }

    /// True if the game plays somewhere else than before.
    fn find_game_key(&mut self) -> bool {
        let game = &self.routed(Channel::Game);
        let key = match &self.default_id {
            Some(id) if game.mpv_device_id == SYSTEM_DEFAULT => {
                ChannelOutput { mpv_device_id: id.clone(), channel_offset: 0, ..game.clone() }.key()
            }
            _ => game.key(),
        };
        let before = std::mem::replace(&mut self.game_key, key);
        before != self.game_key && !is_same_sink(&before, &self.game_key)
    }

    /// The output the game really plays on: latency and calibrations are kept under it. For "System default" the device
    /// that is the default now.
    pub fn game_key(&self) -> &str {
        &self.game_key
    }

    /// The device behind the game's output is not known yet.
    pub fn is_game_unknown(&self) -> bool {
        self.game_key.rsplit_once('|').is_none_or(|(id, _)| id == SYSTEM_DEFAULT)
    }

    /// "JBL Charge 5", or "System default · Speakers".
    pub fn game_name(&self) -> String {
        let (id, game) = (self.game_id(), self.routed(Channel::Game));
        if game.mpv_device_id != SYSTEM_DEFAULT {
            return self.seen.get(id).map_or_else(|| self.name_of(&game), |s| s.name.clone());
        }
        let system_default = text::get("output.system_default", "System default");
        self.seen.get(id).map_or(system_default.clone(), |s| format!("{system_default} · {}", s.name))
    }

    /// As stored or last seen; the technical id only if nothing better is known.
    pub fn name_of(&self, output: &ChannelOutput) -> String {
        if output.mpv_device_id == SYSTEM_DEFAULT {
            return text::get("output.system_default", "System default");
        }
        let seen = || self.seen.get(&output.mpv_device_id).map(|s| s.name.clone());
        output.name.clone().or_else(seen).unwrap_or_else(|| output.mpv_device_id.clone())
    }

    fn game_id(&self) -> &str {
        self.game_key.rsplit_once('|').map_or("", |(id, _)| id)
    }

    /// 0 if nobody set it.
    pub fn game_latency_ms(&self) -> f64 {
        find_by_key(&self.document.latency_ms, &self.game_key).unwrap_or(0.0)
    }

    pub fn set_game_latency_ms(&mut self, ms: f64) {
        self.document.latency_ms.insert(self.game_key.clone(), ms.round().clamp(0.0, MAX_LATENCY_MS));
    }

    pub fn game_kind(&self) -> OutputKind {
        self.seen.get(self.game_id()).map(|s| s.kind).unwrap_or_default()
    }

    /// How late a player's microphone is on the game's output, and whether that was measured.
    pub fn mic_delay(&self, player: &PlayerConfig) -> MicDelay {
        let total_ms = find_by_key(&player.calibrations, &self.game_key);
        latency_model::mic_delay(total_ms, self.game_latency_ms(), self.game_kind())
    }

    /// The PortAudio device behind the game's output. The microphones, the sync clicks and the calibration's tone play
    /// there, so they go the same way as the song.
    pub fn game_device(&self, backend: &dyn AudioBackend) -> Option<String> {
        let devices = backend.devices();
        let outputs: Vec<&AudioDevice> = devices.iter().filter(|d| d.is_output() && !is_hidden(&d.name)).collect();
        let default = || outputs.iter().find(|d| d.is_default_output).map(|d| d.id.clone());
        let game = self.routed(Channel::Game);
        if game.mpv_device_id == SYSTEM_DEFAULT {
            return default().or_else(|| outputs.first().map(|d| d.id.clone()));
        }
        let speaker = self.seen.get(&game.mpv_device_id);
        if let Some(id) = speaker.and_then(|s| s.sink.as_deref()).and_then(|sink| backend.sink_output_id(sink)) {
            return Some(id);
        }
        let name = speaker.map(|s| s.name.clone()).or(game.name)?;
        outputs.iter().find(|d| d.name == name).map(|d| d.id.clone()).or_else(default)
    }

    /// Each speaker once, or each pair of channels; the one the system plays on is marked. "System default" itself only
    /// while that speaker is not known, or it is still chosen.
    pub fn options(&self, backend: &dyn AudioBackend) -> Vec<OutputOption> {
        let devices = backend.devices();
        let system_default =
            || OutputOption { key: ChannelOutput::default().key(), label: text::get("output.system_default", "System default") };
        let mut options = vec![];
        let chosen = [Channel::Game, Channel::Preview].map(|c| self.of(c).mpv_device_id.as_str());
        if self.default_id.is_none() || chosen.contains(&SYSTEM_DEFAULT) {
            options.push(system_default());
        }
        for speaker in self.present.iter().flatten() {
            let suffix = if self.default_id.as_ref() == Some(&speaker.id) {
                text::get("output.default_suffix", " (default)")
            } else {
                String::new()
            };
            for output in pairs_of(speaker, &devices) {
                let (first, name) = (output.channel_offset + 1, speaker.name.as_str());
                let label = if output.device_channels > 2 {
                    text::format("output.channels", "{0} — Ch {1}–{2}", &[name.into(), first.into(), (first + 1).into()])
                } else {
                    name.to_owned()
                };
                options.push(OutputOption { key: output.key(), label: label + &suffix });
            }
        }
        options
    }

    /// Chooses one of the [`options`](Self::options). `None` if there is none with this key.
    pub fn choose(&mut self, channel: Channel, key: &str, backend: &dyn AudioBackend) -> Option<News> {
        let devices = backend.devices();
        let found = self.present.iter().flatten().flat_map(|s| pairs_of(s, &devices)).find(|o| o.key() == key);
        let is_default = || (key == ChannelOutput::default().key()).then(ChannelOutput::default);
        let next = found.or_else(is_default)?;
        *self.of_mut(channel) = ChannelOutput { gain: self.of(channel).gain, ..next };
        self.stand_ins[channel as usize] = None;
        let game_moved = self.find_game_key() && self.present.is_some();
        Some(News { route: vec![channel], game_moved, ..News::default() })
    }

    pub fn set_gain(&mut self, channel: Channel, gain: f64) {
        self.of_mut(channel).gain = gain.clamp(0.0, 1.0);
    }
}

fn stands_in(chosen: &str, now: &str) -> String {
    text::format("output.stands_in_detail", "{0} — {1} plays until it is back.", &[chosen.into(), now.into()])
}

const CHANNELS: [Channel; 2] = [Channel::Game, Channel::Preview];

/// The sound server's stand-in for "no speaker at all": nobody hears it.
fn is_placeholder(id: &str) -> bool {
    sink_of(id) == Some("auto_null")
}

fn label_of(channel: Channel) -> String {
    match channel {
        Channel::Game => text::get("output.game", "Game"),
        Channel::Preview => text::get("output.preview", "Preview"),
    }
}

fn is_hidden(name: &str) -> bool {
    let name = name.to_lowercase();
    HIDDEN.iter().any(|h| name.contains(h))
}

fn output_on(speaker: &Speaker) -> ChannelOutput {
    ChannelOutput { mpv_device_id: speaker.id.clone(), name: Some(speaker.name.clone()), ..Default::default() }
}

fn pairs_of(speaker: &Speaker, devices: &[AudioDevice]) -> Vec<ChannelOutput> {
    let channels = devices.iter().find(|d| d.name == speaker.name && d.is_output()).map_or(2, |d| d.max_output_channels.max(2));
    let pair = |n: usize| ChannelOutput { device_channels: channels as i32, channel_offset: n as i32 * 2, ..output_on(speaker) };
    (0..channels / 2).map(pair).collect()
}

/// The name of a sound server's speaker, whichever of its two interfaces it is reached through.
fn sink_of(id: &str) -> Option<&str> {
    id.strip_prefix("pipewire/").or_else(|| id.strip_prefix("pulse/")).filter(|sink| !sink.is_empty())
}

fn is_same_sink(a: &str, b: &str) -> bool {
    sink_of(a).is_some_and(|sink| sink_of(b) == Some(sink))
}

/// What is kept for an output. Ultrastar DJ reaches a Linux speaker as `pulse/…` and keeps its latencies and calibrations
/// under that; here it is `pipewire/…`.
fn find_by_key(by_key: &BTreeMap<String, f64>, key: &str) -> Option<f64> {
    by_key.get(key).copied().or_else(|| by_key.iter().find(|(k, _)| is_same_sink(k, key)).map(|(_, ms)| *ms))
}
