//! Phones as microphones at the desk. A phone takes a place among the eight, after the computer's own microphones, and
//! keeps it while the app runs; then it is a microphone like any other. What is set up for it is kept by its id, in a file
//! of its own, so the players' files stay as they were.

use std::collections::{BTreeMap, HashSet};

use uk_audio::phones::is_phone;
use uk_core::localization::text;
use uk_core::players::{MicBinding, MicChannelSide, MicMark, PlayerConfig};
use uk_store::documents::{Document, PhoneMicsDocument, PlayersDocument};

use super::{Answer, DeskEvent, Inner, State};

/// The places that are phones, and what was in each before.
#[derive(Default)]
pub(super) struct Seats(BTreeMap<i32, Seat>);

struct Seat {
    /// The phone's device id.
    device: String,
    before: Option<PlayerConfig>,
}

/// A place that is a phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneSeat {
    pub player_id: i32,
    pub device_id: String,
}

impl Seats {
    pub fn all(&self) -> Vec<PhoneSeat> {
        self.0.iter().map(|(&player_id, seat)| PhoneSeat { player_id, device_id: seat.device.clone() }).collect()
    }

    pub fn is_phone(&self, player_id: i32) -> bool {
        self.0.contains_key(&player_id)
    }

    fn of(&self, device: &str) -> Option<i32> {
        self.0.iter().find(|(_, seat)| seat.device == device).map(|(&id, _)| id)
    }

    /// The players as their files keep them: a phone's place as it was before it.
    pub fn kept(&self, players: &[PlayerConfig]) -> PlayersDocument {
        let own = players.iter().filter(|player| !self.0.contains_key(&player.id)).cloned();
        let mut kept: Vec<_> = own.chain(self.0.values().filter_map(|seat| seat.before.clone())).collect();
        kept.sort_by_key(|player| player.id);
        PlayersDocument { players: kept }
    }
}

/// 5 to 8 first, whose colours no microphone of the computer has in most homes.
fn places() -> impl Iterator<Item = i32> {
    let added = PlayerConfig::ALWAYS_THERE + 1..=PlayerConfig::MAX_PLAYERS;
    added.chain(1..=PlayerConfig::ALWAYS_THERE)
}

impl State {
    /// Gives a phone a place, if it has none. `false`: there is none left, or it had one.
    pub(super) fn seat_phone(&mut self, inner: &Inner, device: &str) -> bool {
        if !is_phone(device) || self.seats.of(device).is_some() {
            return false;
        }
        let Some(id) = self.free_place(&self.present.clone()) else {
            log::info!("A phone has no place: all are taken");
            return false;
        };
        // One that was a phone's and is gone for now gives way.
        if self.seats.is_phone(id) {
            self.unseat(id);
        }
        let before = self.players.iter().find(|p| p.id == id).cloned();
        let mut phone = PhoneMicsDocument::load(&inner.store).phones.remove(device).unwrap_or_else(|| PlayerConfig::new(id));
        phone.id = id;
        phone.color = PlayerConfig::COLORS[(id - 1) as usize].to_owned();
        phone.mark = MicMark::Plain;
        phone.singer_name = None;
        phone.mic_name = None;
        phone.mic = Some(MicBinding::new(device.to_owned(), MicChannelSide::Mono));
        self.players.retain(|p| p.id != id);
        let at = self.players.iter().position(|p| p.id > id).unwrap_or(self.players.len());
        self.players.insert(at, phone);
        self.seats.0.insert(id, Seat { device: device.to_owned(), before });
        self.answered.remove(&id);
        self.off_tonight.remove(&id);
        log::info!("A phone is microphone {id}");
        self.say(DeskEvent::PlayersChanged);
        self.say(DeskEvent::Changed);
        true
    }

    /// The first place with no microphone of the computer's; with none, one of a phone that is not there.
    fn free_place(&self, present: &HashSet<String>) -> Option<i32> {
        let has_mic = |id: i32| self.players.iter().any(|p| p.id == id && p.mic.is_some());
        places().find(|&id| !has_mic(id)).or_else(|| {
            let gone = |id: &i32| self.seats.0.get(id).is_some_and(|seat| !present.contains(&seat.device));
            places().find(gone)
        })
    }

    /// The place is what it was before the phone.
    pub(super) fn unseat(&mut self, player_id: i32) {
        let Some(seat) = self.seats.0.remove(&player_id) else { return };
        self.players.retain(|p| p.id != player_id);
        if let Some(before) = seat.before {
            let at = self.players.iter().position(|p| p.id > player_id).unwrap_or(self.players.len());
            self.players.insert(at, before);
        }
        self.answered.remove(&player_id);
        self.off_tonight.remove(&player_id);
        self.tested.remove(&player_id);
        self.calibration.take_if(|c| c.player_id == player_id);
        self.say(DeskEvent::PlayersChanged);
        self.say(DeskEvent::Changed);
    }

    /// Keeps what each phone was set up with.
    pub(super) fn keep_phones(&self, inner: &Inner, players: &[PlayerConfig]) -> Answer<()> {
        if self.seats.0.is_empty() {
            return Ok(());
        }
        let mut document = PhoneMicsDocument::load(&inner.store);
        let before = document.clone();
        for (id, seat) in &self.seats.0 {
            if let Some(player) = players.iter().find(|p| p.id == *id) {
                let kept = PlayerConfig { singer_name: None, mic_name: None, ..player.clone() };
                document.phones.insert(seat.device.clone(), kept);
            }
        }
        if document != before {
            document.save(&inner.store).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// What the TV calls a phone: "Ola's phone", or "Phone" with no name.
    pub(super) fn call_phone(&mut self, device: &str, owner: Option<&str>) {
        let Some(id) = self.seats.of(device) else { return };
        let name = match owner {
            Some(owner) => text::format("mic.phone_of", "{0}'s phone", &[owner.into()]),
            None => text::get("mic.phone", "Phone"),
        };
        let Some(player) = self.players.iter_mut().find(|p| p.id == id && p.mic_name.as_ref() != Some(&name)) else { return };
        player.mic_name = Some(name);
        self.say(DeskEvent::PlayersChanged);
        self.say(DeskEvent::Changed);
    }

    /// The place of the phone with this device id.
    pub(super) fn place_of_phone(&self, device: &str) -> Option<i32> {
        self.seats.of(device)
    }

    /// Whether another phone could have a place.
    pub(super) fn has_place_for_a_phone(&self) -> bool {
        self.free_place(&self.present).is_some()
    }
}
