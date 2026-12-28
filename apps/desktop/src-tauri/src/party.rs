//! The evening's bookkeeping: the players, the queue and who sings what, the guests' requests, and the song on stage.
//! Pure: what the library knows about the songs comes in from outside, and [`crate::stage`] does what takes time. The players
//! are those of `uk-app`'s desk and what the stage does is its own: both are told here after every change.
//!
//! `uk-core`'s `Playlist` knows its entries by their song only. Here an entry has an id of its own (a song may be queued
//! twice) and its singers; the rules (who sings which voice, requests, playback) are `uk-core`'s.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;
use uk_app::floor::{Floor, FloorView, FloorWho};
use uk_app::songbook::{PartyView, QueueRow};
use uk_audio::mics::VoiceEvent;
use uk_core::game::Difficulty;
use uk_core::game::duet_voices::{DuetChoice, singers};
use uk_core::history::SingingSession;
use uk_core::localization::text;
use uk_core::playback::PlaybackState;
use uk_core::players::{EveningSingers, NextSinger, PlayerConfig, Who as Holder};
use uk_core::queue::{SavedParty, SavedQueueEntry, SavedRequest};
use uk_core::songbook::{NewRequest, QueueView};
use uk_core::songs::Song;
use uk_songbook::{
    DeskRequest, MicCommand, MicRefused, MicsNow, NextPlan, PhoneSlot, QueueAdd, QueueRefused, RequestDesk, SingerChange,
    SingerRefused,
};
use uk_store::documents::Document;

use crate::mirrors;

const STUCK_FOR: Duration = Duration::from_secs(180);

// --- What is kept ---

/// `party.json`: [`SavedParty`] and the fields that came later.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartyDocument {
    queue: Vec<SavedEntry>,
    requests: Vec<SavedRequest>,
    new_songs_for: Vec<i32>,
    evening: EveningSingers,
    holders: Vec<(i32, Holder)>,
    /// When a name, a microphone, the queue or the song last changed. Files from before 2026-12-22 have none.
    #[serde(skip_serializing_if = "Option::is_none")]
    changed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct SavedEntry {
    #[serde(flatten)]
    entry: SavedQueueEntry,
    #[serde(flatten)]
    who: Who,
    /// The singers a phone chose, by name or as a microphone's voice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    named: Vec<NextSinger>,
}

impl Document for PartyDocument {
    const NAME: &str = <SavedParty as Document>::NAME;

    fn first_start() -> Self {
        Self::default()
    }
}

/// Who sings a song.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Who {
    /// Empty: everyone who is set up.
    pub players: Vec<i32>,
    /// The host's choice for a duet. None: the first two take a voice each; of more than four everyone sings, in turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub voices: Option<Voices>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
pub struct Voices {
    pub voice1: Vec<i32>,
    pub voice2: Vec<i32>,
}

impl Who {
    fn just(players: &[i32]) -> Self {
        Self { players: players.to_vec(), voices: None }
    }

    /// Every player at most once, in their order; whoever has a voice also sings.
    fn tidy(mut self) -> Self {
        if let Some(voices) = &self.voices {
            self.players = [voices.voice1.as_slice(), &voices.voice2].concat();
        }
        self.players.sort_unstable();
        self.players.dedup();
        self
    }
}

// --- What the page sees ---

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub difficulty: mirrors::Difficulty,
    pub id: i32,
    pub color: String,
    pub mark: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Singer {
    pub player_id: i32,
    /// 0, 1, or −1 for both.
    pub voice: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Guest {
    pub name: String,
    /// From before a restart: no phone follows the song any more.
    pub from_before: bool,
}

/// A singer a phone chose for a song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NamedSinger {
    pub who: FloorWho,
    /// 0 or 1 in a duet.
    pub voice: Option<u32>,
}

impl From<&NextSinger> for NamedSinger {
    fn from(singer: &NextSinger) -> Self {
        Self { who: singer.who.clone().into(), voice: singer.voice.map(|voice| voice as u32) }
    }
}

impl From<NamedSinger> for NextSinger {
    fn from(singer: NamedSinger) -> Self {
        let who = match singer.who {
            FloorWho::Name(name) => Holder::Name(name),
            FloorWho::Voice(mic) => Holder::Voice(mic),
        };
        Self { who, voice: singer.voice.map(|voice| voice as usize) }
    }
}

/// A song in the queue, requested or on stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PartySong {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub is_duet: bool,
    pub voice_names: [Option<String>; 2],
    /// Why it cannot be loaded now.
    pub unavailable: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct QueueEntry {
    pub id: u32,
    pub song: PartySong,
    pub guest: Option<Guest>,
    /// As chosen.
    pub who: Who,
    /// As it would be now.
    pub singers: Vec<Singer>,
    /// As a phone chose them. Empty: whoever holds a microphone (or as the host chose, in `who`).
    pub named: Vec<NamedSinger>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GuestRequest {
    pub id: String,
    pub song: PartySong,
    pub guest: Guest,
}

/// The song on its way to the stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Loading {
    pub title: String,
    pub artist: String,
}

/// What the queue's side needs of the stage. The rest is in [`crate::player::TransportState`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StageView {
    pub state: mirrors::PlaybackState,
    pub song: Option<PartySong>,
    pub loading: Option<Loading>,
    pub guest: Option<Guest>,
    pub who: Who,
    pub singers: Vec<Singer>,
    pub can_load: bool,
}

/// A phone in the browser's warning: the TV can show the way through it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PhoneHelp {
    /// Tonight's singer it belongs to.
    pub name: Option<String>,
    /// "iphone" or "android".
    pub browser: String,
    /// The address that phone opened the songbook by: the number its warning shows.
    pub address: String,
}

/// Everything, after every change: it is small.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct PartyChanged {
    /// Goes up with every change: an older one that comes late is ignored.
    pub revision: u32,
    pub players: Vec<Player>,
    /// Who sings the songs that are queued from now on. Empty: everyone who is set up.
    pub new_songs_for: Vec<i32>,
    pub queue: Vec<QueueEntry>,
    pub requests: Vec<GuestRequest>,
    pub stage: StageView,
    /// Tonight's singers, in the order they came.
    pub evening: Vec<String>,
    /// Names, holders of microphones, a line-up, a queue or requests: there is an evening to end, also with nothing sung.
    pub left_over: bool,
    /// The microphones between songs, and who takes which for the next song.
    pub floor: FloorView,
    pub phone_help: Vec<PhoneHelp>,
}

// --- The party ---

struct Entry {
    id: u32,
    song: Song,
    who: Who,
    named: Vec<NextSinger>,
}

struct OnStage {
    /// Only a TV preload follows changes at the head of the queue.
    ahead: bool,
    /// The plan's name for it: the queue entry's id, else the load's.
    key: u32,
    /// With its notes.
    song: Song,
    who: Who,
    named: Vec<NextSinger>,
    /// Who sang which voice when the host last said yes to it. Only a duet needs one.
    agreed: Option<Vec<Singer>>,
}

#[derive(Default)]
struct Stage {
    state: PlaybackState,
    on: Option<OnStage>,
    loading: Option<(u32, Loading)>,
}

impl Stage {
    /// The song of this key, loaded and not yet counted down. A finished one is still here, under its old key.
    fn waiting(&mut self, key: u32) -> Option<&mut OnStage> {
        let (is_loaded, is_over) = (self.state == PlaybackState::Loaded, self.state.can_stop());
        // Ahead: it may be there before the stage says so
        self.on.as_mut().filter(|on| on.key == key && !is_over && (is_loaded || on.ahead))
    }
}

#[derive(Default)]
pub struct Party {
    pub defaults: uk_app::stage::GameDefaults,
    players: Vec<PlayerConfig>,
    new_songs_for: Vec<i32>,
    queue: Vec<Entry>,
    desk: RequestDesk,
    stage: Stage,
    /// Numbers entries and loads.
    last_id: u32,
    revision: u32,
    /// Tonight's singers (D22). They go when the evening ends (rule 20 of docs/ui).
    evening: EveningSingers,
    /// Who will sing the songs phones ordered that are still being made, by the order's id. Not kept over a restart, as the
    /// orders are not.
    ordered: HashMap<String, Vec<NextSinger>>,
    floor: Floor,
    /// The places that are phones, and whose.
    phones: Vec<PhoneSlot>,
    /// Those of them whose owner was given theirs.
    phones_given: Vec<(i32, String)>,
    /// Phones in the browser's warning, on the way to being microphones: whose, what is shown of it, since when.
    stuck: Vec<(String, PhoneHelp, Instant)>,
    changed_at: Option<DateTime<Utc>>,
    /// The last song of this evening. Not kept over a restart: the history has it.
    song_ended_at: Option<DateTime<Utc>>,
    /// A phone took this song's start back: it does not start by itself again.
    taken_back: Option<u32>,
}

/// Where a song for the stage comes from.
#[derive(Debug, Clone, PartialEq, Deserialize, Type)]
pub enum LoadFrom {
    Library(String),
    /// Leaves the queue once it is loaded.
    Queue(u32),
    /// TV preload. Stay in the phone queue until the song starts.
    Ahead(u32),
    /// Is accepted once it is loaded.
    Request(String),
}

/// Why something was not done, for the host.
pub type Refused = String;

pub fn gone() -> Refused {
    text::get("transport.gone", "This song is no longer available")
}

impl Party {
    /// Songs that are no longer in the library are left out.
    pub fn restore(document: PartyDocument, players: Vec<PlayerConfig>, find: impl Fn(&str) -> Option<Song>) -> Self {
        let queue = document.queue.iter().map(|saved| saved.entry.clone()).collect();
        let (desk, songs) = RequestDesk::restore(&SavedParty { queue, requests: document.requests }, &find);
        let mut party =
            Self { players, evening: document.evening, new_songs_for: document.new_songs_for, desk, ..Self::default() };
        party.changed_at = document.changed_at;
        party.follow_slots();
        for (mic, holder) in document.holders {
            party.floor.take(mic, holder);
        }
        // What was left out there is missing in the same places here
        let who = document.queue.into_iter().filter(|saved| find(&saved.entry.song_id).is_some()).map(|s| (s.who, s.named));
        for (song, (who, named)) in songs.into_iter().zip(who) {
            party.add(song, who, named);
        }
        party.follow_floor();
        party
    }

    pub fn to_save(&self) -> PartyDocument {
        let queue = self.queue.iter().map(|entry| SavedEntry {
            entry: SavedQueueEntry { song_id: entry.song.id.clone(), guest: self.guest_of(&entry.song.id).map(|g| g.name) },
            who: entry.who.clone(),
            named: entry.named.clone(),
        });
        PartyDocument {
            queue: queue.collect(),
            requests: self.view(|view| view.desk.to_save(QueueView::default())).requests,
            new_songs_for: self.new_songs_for.clone(),
            evening: self.evening.clone(),
            holders: self.floor.mics().iter().filter_map(|m| Some((m.mic, m.holder.clone()?))).collect(),
            changed_at: self.changed_at,
        }
    }

    // --- The evening's end (rule 20 of docs/ui) ---

    /// Something that belongs to the evening is another now.
    pub fn touch(&mut self, now: DateTime<Utc>) {
        self.changed_at = Some(now);
    }

    /// `last_evening`: when the last one ended, for a file that does not say when it changed. Neither known: as of now.
    pub fn changed_before(&mut self, last_evening: Option<DateTime<Utc>>, now: DateTime<Utc>) {
        self.changed_at = self.changed_at.or(last_evening).or(Some(now));
    }

    /// Names, holders of microphones, a line-up, a queue or requests are left.
    pub fn left_over(&self) -> bool {
        let is_held = self.floor.mics().iter().any(|now| now.holder.is_some());
        !self.evening.is_empty() || is_held || !self.queue.is_empty() || !self.desk.waiting().is_empty()
    }

    /// Nobody touched what is left for six hours. Not while a song runs or loads.
    pub fn is_over(&self, now: DateTime<Utc>) -> bool {
        let is_quiet = !self.is_singing() && self.stage.loading.is_none();
        is_quiet && self.left_over() && self.changed_at.is_some_and(|last| SingingSession::is_idle(last, now))
    }

    /// Tonight's singers, who holds which microphone, the last line-up, the queue and the requests go. A song that waits on
    /// the stage goes too ([`discard_stale_preload`](Self::discard_stale_preload)). Not during a song.
    pub fn end_evening(&mut self) {
        self.evening = EveningSingers::default();
        self.ordered.clear();
        self.new_songs_for.clear();
        self.floor.end_evening();
        self.desk.end_evening();
        self.queue.clear();
        self.stage.loading = None;
        self.song_ended_at = None;
        self.taken_back = None;
        if let Some(on) = &mut self.stage.on {
            on.ahead = true;
        }
    }

    pub fn song_ended_at(&self) -> Option<DateTime<Utc>> {
        self.song_ended_at
    }

    // --- Players ---

    /// As the desk has them now.
    pub fn set_players(&mut self, players: Vec<PlayerConfig>) {
        self.players = players;
        self.follow_floor();
    }

    /// The places that are phones now, each with its phone's id. A new one is its owner's to hold; one whose owner took
    /// another microphone since is to go: those are the answer.
    pub fn set_phones(&mut self, seats: &[(i32, String)]) -> Vec<(i32, String)> {
        let mut go = Vec::new();
        self.phones.clear();
        self.phones_given.retain(|given| seats.contains(given));
        self.floor.set_phones(&seats.iter().map(|(mic, _)| *mic).collect::<Vec<_>>());
        for seat in seats {
            let (mic, phone) = seat;
            let of = self.evening.of_phone_own(phone).map(|singer| singer.name.clone());
            if let Some(name) = &of {
                let owner = Holder::Name(name.clone());
                if self.is_to_give(seat) {
                    self.floor.take(*mic, owner);
                    self.phones_given.push(seat.clone());
                } else if self.has_left(*mic, &owner) {
                    go.push(seat.clone());
                }
            } else {
                // The evening ended, or they left it: theirs again once they are back
                self.phones_given.retain(|given| given != seat);
            }
            self.phones.push(PhoneSlot { mic: *mic, phone: phone.clone(), of });
        }
        go
    }

    /// Whether [`set_phones`](Self::set_phones) would change something.
    pub fn phones_differ(&self, seats: &[(i32, String)]) -> bool {
        let same = self.phones.len() == seats.len()
            && self.phones.iter().zip(seats).all(|(slot, (mic, phone))| {
                let of = self.evening.of_phone_own(phone).map(|singer| &singer.name);
                slot.mic == *mic && slot.phone == *phone && slot.of.as_ref() == of
            });
        let has_news = self.phones.iter().any(|slot| {
            slot.of.as_ref().is_some_and(|name| {
                self.is_to_give(&(slot.mic, slot.phone.clone())) || self.has_left(slot.mic, &Holder::Name(name.clone()))
            })
        });
        let is_unmarked = seats.iter().any(|(mic, _)| self.floor.mics().iter().any(|now| now.mic == *mic && !now.phone));
        !same || has_news || is_unmarked
    }

    /// A phone's place that the floor knows of and whose owner has not been given it yet.
    fn is_to_give(&self, seat: &(i32, String)) -> bool {
        !self.phones_given.contains(seat) && self.floor.mics().iter().any(|now| now.mic == seat.0)
    }

    /// Nobody holds this microphone and its owner holds another one.
    fn has_left(&self, mic: i32, owner: &Holder) -> bool {
        let now = self.floor.mics();
        now.iter().any(|now| now.mic == mic && now.holder.is_none())
            && now.iter().any(|now| now.mic != mic && now.holder.as_ref().is_some_and(|holder| holder.is(owner)))
    }

    /// What a phone at this place is told: whether its person's song is on, whether it is to be heard for the one that
    /// waits on the stage, and whether a voice is heard from it.
    pub fn phone_hears(&self, mic: i32) -> (bool, bool, bool) {
        let in_song = self.floor.singing().contains(&mic);
        let planned = self.stage.on.is_some()
            && self.floor.check().is_some_and(|check| check.plan.takes.iter().any(|take| take.mic == Some(mic)));
        let heard = self.floor.view().mics.iter().any(|now| now.mic == mic && now.speaking);
        (in_song, planned, heard)
    }

    /// Who is there to sing. On the stage they also need a microphone: [`placed`](Self::placed).
    fn available(&self) -> Vec<i32> {
        self.players.iter().filter(|player| player.active).map(|player| player.id).collect()
    }

    pub fn set_new_songs_for(&mut self, players: Vec<i32>) {
        self.new_songs_for = Who { players, voices: None }.tidy().players;
    }

    fn singers_of(&self, who: &Who, voices: usize) -> Vec<Singer> {
        Self::singers_among(self.available(), who, voices)
    }

    fn singers_among(available: Vec<i32>, who: &Who, voices: usize) -> Vec<Singer> {
        let chosen: Vec<i32> = available.iter().copied().filter(|id| who.players.contains(id)).collect();
        // Nobody of them is set up any more: as if nobody was chosen
        let available = if chosen.is_empty() { available } else { chosen };
        let voices_chosen = who.voices.clone().map(|v| DuetChoice { voice1_player_ids: v.voice1, voice2_player_ids: v.voice2 });
        let singers = singers(&available, voices, voices_chosen.as_ref());
        singers.into_iter().map(|s| Singer { player_id: s.player_id, voice: s.voice }).collect()
    }

    // --- Queue ---

    fn next_id(&mut self) -> u32 {
        self.last_id += 1;
        self.last_id
    }

    fn add(&mut self, song: Song, who: Who, named: Vec<NextSinger>) {
        let id = self.next_id();
        self.queue.push(Entry { id, song, who: who.tidy(), named });
    }

    /// At the end. `players`: None: whoever new songs are for.
    pub fn enqueue(&mut self, song: Song, players: Option<Vec<i32>>) {
        let who = players.map_or_else(|| Who::just(&self.new_songs_for), |players| Who::just(&players));
        let named = self.named_defaults(&who, if song.is_duet { 2 } else { 1 });
        self.add(song, who, named);
    }

    /// From a phone, with its singers checked against tonight's and the microphones; next or at the end. The entry's id.
    pub fn add_from_phone(&mut self, song: Song, add: &QueueAdd) -> Result<u32, QueueRefused> {
        let named = add.checked(song.is_duet, &self.evening, &self.players)?;
        let id = self.next_id();
        let entry = Entry { id, song, who: Who::default(), named };
        if add.next {
            self.queue.insert(0, entry)
        } else {
            self.queue.push(entry)
        }
        self.follow_floor();
        Ok(id)
    }

    /// The host chose names on a song's page; with an entry's id for a song that is queued already. The answer is its id.
    pub fn name_singers(&mut self, song: Song, entry: Option<u32>, add: &QueueAdd) -> Result<u32, QueueRefused> {
        let named = add.checked(song.is_duet, &self.evening, &self.players)?;
        let id = match entry {
            Some(id) => self.set_singers(id, &named, &Who::default()).then_some(id).ok_or(QueueRefused::UnknownSong)?,
            None => {
                let id = self.next_id();
                let at = if add.next { 0 } else { self.queue.len() };
                self.queue.insert(at, Entry { id, song, who: Who::default(), named });
                id
            }
        };
        self.follow_floor();
        Ok(id)
    }

    /// So many can sing one song with the microphones there are.
    pub fn most_singers(&self) -> usize {
        uk_songbook::most_singers(self.players.len())
    }

    /// From a phone: others sing a queued song, which keeps its place. Also the one that waits on the stage, until its
    /// countdown.
    pub fn name_queued(&mut self, id: u32, singers: &[NextSinger]) -> Result<(), QueueRefused> {
        let queued = self.queue.iter().find(|entry| entry.id == id).map(|entry| &entry.song);
        let song = queued.or_else(|| self.stage.waiting(id).map(|on| &on.song)).ok_or(QueueRefused::UnknownSong)?;
        let named = uk_songbook::checked(singers, song.is_duet, &self.evening, &self.players)?;
        self.set_singers(id, &named, &Who::default());
        Ok(())
    }

    /// Of the queue's entry, and of the same song where it already waits on the stage. False: it is in neither.
    fn set_singers(&mut self, id: u32, named: &[NextSinger], who: &Who) -> bool {
        let entry = self.queue.iter_mut().find(|entry| entry.id == id).map(|entry| (&mut entry.named, &mut entry.who));
        let waiting = self.stage.waiting(id).map(|on| (&mut on.named, &mut on.who));
        let mut found = false;
        for (its_named, its_who) in entry.into_iter().chain(waiting) {
            (*its_named, *its_who, found) = (named.to_vec(), who.clone(), true);
        }
        if found {
            self.follow_floor();
        }
        found
    }

    // --- Songs phones ordered, while they are made ---

    /// Who will sing it. Empty: everybody.
    pub fn name_ordered(&mut self, order: &str, client: &str, singers: &[NextSinger]) -> Result<(), QueueRefused> {
        let everybody;
        let singers = if singers.is_empty() {
            let me = self.evening.of_phone_own(client).map(|own| own.name.as_str());
            everybody = uk_songbook::everybody(me, false, &self.evening, &self.microphones());
            &everybody
        } else {
            singers
        };
        let named = uk_songbook::checked(singers, false, &self.evening, &self.players)?;
        self.ordered.insert(order.to_owned(), named);
        Ok(())
    }

    pub fn ordered(&self, order: &str) -> &[NextSinger] {
        self.ordered.get(order).map_or(&[], Vec::as_slice)
    }

    pub fn forget_ordered(&mut self, order: &str) {
        self.ordered.remove(order);
    }

    /// The finished song goes to the end of the queue. With nobody left of its singers it is for the phone that ordered it,
    /// which was `singer` then.
    pub fn queue_ordered(&mut self, song: Song, order: &str, client: &str, singer: &str) -> Result<(), QueueRefused> {
        let mut who: Vec<Holder> = Vec::new();
        for one in self.ordered(order) {
            let is_there = match &one.who {
                Holder::Name(name) => self.evening.find(name).is_some(),
                Holder::Voice(mic) => self.players.iter().any(|player| player.id == *mic),
            };
            // A voice may have got the name of somebody who is in it already
            if is_there && !who.iter().any(|before| before.is(&one.who)) {
                who.push(one.who.clone());
            }
        }
        if who.is_empty() {
            let own = self.evening.of_phone_own(client).map_or(singer, |own| &own.name);
            who.push(Holder::Name(own.to_owned()));
        }
        let voiced = |(index, who)| NextSinger { who, voice: song.is_duet.then_some(index % 2) };
        let singers = who.into_iter().enumerate().map(voiced).collect();
        let add = QueueAdd { song_id: song.id.clone(), singers, next: false, client_id: client.to_owned() };
        self.add_from_phone(song, &add)?;
        self.forget_ordered(order);
        Ok(())
    }

    // --- Tonight's singers ---

    pub fn evening(&self) -> &EveningSingers {
        &self.evening
    }

    /// The name as kept. A new name follows the singer everywhere: the microphone they hold, the plan, the queue. One who
    /// left puts their microphone down.
    pub fn change_singers(&mut self, change: SingerChange) -> Result<String, SingerRefused> {
        let kept = |name: &str| self.evening.find(name).map(|singer| singer.name.clone());
        let old = match &change {
            SingerChange::Join { client_id, .. } => self.evening.of_phone_own(client_id).map(|own| own.name.clone()),
            SingerChange::Rename { old, .. } => kept(old),
            SingerChange::Claim { .. }
            | SingerChange::Add { .. }
            | SingerChange::Difficulty { .. }
            | SingerChange::Remove { .. } => None,
        };
        let is_removal = matches!(change, SingerChange::Remove { .. });
        let name = change.apply(&mut self.evening, &self.players)?;
        if is_removal {
            self.leave(&Holder::Name(name.clone()));
        } else if let Some(old) = old.filter(|old| *old != name) {
            self.rename(&Holder::Name(old), &Holder::Name(name.clone()));
        }
        Ok(name)
    }

    /// Songs queued for others as well stay for them; one that was only theirs goes. Points and a song that runs stay.
    fn leave(&mut self, who: &Holder) {
        self.floor.put_down(who);
        // False: nobody is left of those who were named
        let without = |named: &mut Vec<NextSinger>| {
            let before = named.len();
            named.retain(|singer| !singer.who.is(who));
            before == 0 || !named.is_empty()
        };
        self.queue.retain_mut(|entry| without(&mut entry.named));
        self.ordered.retain(|_, named| without(named));
        let waits = self.stage.state == PlaybackState::Loaded;
        if let Some(on) = self.stage.on.as_mut().filter(|_| !self.stage.state.can_stop())
            && !without(&mut on.named)
            && waits
        {
            on.ahead = true;
        }
    }

    /// Everywhere a singer is named.
    fn rename(&mut self, from: &Holder, to: &Holder) {
        self.floor.rename(from, to);
        let named = self.queue.iter_mut().map(|entry| &mut entry.named).chain(self.stage.on.as_mut().map(|on| &mut on.named));
        for singer in named.chain(self.ordered.values_mut()).flatten().filter(|singer| singer.who.is(from)) {
            singer.who = to.clone();
        }
    }

    /// The singers phones named for each queued song and the one on the stage, by its entry id.
    pub fn queue_singers(&self) -> HashMap<String, Vec<NextSinger>> {
        let on_stage = self.stage.on.iter().map(|on| (on.key, &on.named));
        let all = on_stage.chain(self.queue.iter().map(|entry| (entry.id, &entry.named)));
        all.filter(|(_, named)| !named.is_empty()).map(|(id, named)| (id.to_string(), named.clone())).collect()
    }

    // --- The microphones as phones see them ---

    pub fn voice_names(&self) -> [Option<String>; 2] {
        let song = self.on_stage().or_else(|| self.queue.first().map(|entry| &entry.song));
        std::array::from_fn(|i| song.and_then(|s| s.voice_name(i)).map(str::to_owned))
    }

    pub fn microphones(&self) -> MicsNow {
        MicsNow {
            voice_names: self.voice_names(),
            players: self.players.clone(),
            now: self.floor.mics().to_vec(),
            next: self.floor.check().cloned(),
            next_entry_id: self.floor.next_key().map(|key| key.to_string()).unwrap_or_default(),
            after_this: self.after_this(),
            singing: self.floor.singing(),
            phones: self.phones.clone(),
        }
    }

    /// While a song runs: who takes which microphone for the first of the queue.
    fn after_this(&self) -> Option<NextPlan> {
        let entry = self.queue.first().filter(|_| self.is_singing())?;
        let voices = if entry.song.is_duet { 2 } else { 1 };
        let check = self.floor.check_after(self.named_of(&entry.named, &entry.who, voices), voices)?;
        let voice_names = std::array::from_fn(|i| entry.song.voice_name(i).map(str::to_owned));
        Some(NextPlan { entry_id: entry.id.to_string(), check, voice_names })
    }

    /// Take, Pass, naming a voice, "Is this yours?" ([`MicCommand::apply`]) on copies; what it changed is kept.
    pub fn mic_command(&mut self, command: MicCommand) -> Result<(), MicRefused> {
        let (mut evening, mut mics) = (self.evening.clone(), self.microphones());
        command.clone().apply(&mut evening, &mut mics, self.floor.clock())?;
        self.evening = evening;
        let holder = |mic: i32| mics.now.iter().find(|now| now.mic == mic).and_then(|now| now.holder.clone());
        match command {
            MicCommand::Take { mic, .. } | MicCommand::Pass { mic, .. } | MicCommand::Give { mic, .. } => {
                if let Some(who) = holder(mic) {
                    self.floor.take(mic, who);
                }
            }
            MicCommand::Name { mic, .. } => {
                if let Some(name) = holder(mic) {
                    self.floor.take(mic, name.clone());
                    self.rename(&Holder::Voice(mic), &name);
                }
            }
            MicCommand::Mine { .. } | MicCommand::NotMine { .. } => {
                if let Some(next) = mics.next {
                    self.floor.set_check(next);
                }
            }
        }
        Ok(())
    }

    // --- The microphones between songs ---

    /// A voice in a microphone. True: the TV shows something else now.
    pub fn hear(&mut self, voice: &VoiceEvent) -> bool {
        let before = self.floor.view();
        self.floor.hear(voice);
        self.floor.view() != before
    }

    fn named_defaults(&self, who: &Who, parts: usize) -> Vec<NextSinger> {
        if who.players.is_empty() && who.voices.is_none() {
            return self.evening.default_singers(parts);
        }
        Vec::new()
    }

    /// The song's own selection takes precedence over tonight's defaults.
    fn named_of(&self, named: &[NextSinger], who: &Who, voices: usize) -> Vec<NextSinger> {
        if !named.is_empty() {
            return named.to_vec();
        }
        if who.players.is_empty() && who.voices.is_none() {
            return self.named_defaults(who, voices);
        }
        let voice = |voice: i32| (voices > 1 && voice >= 0).then_some(voice as usize);
        let chosen = self.singers_of(who, voices).into_iter();
        chosen.map(|singer| NextSinger { who: Holder::Voice(singer.player_id), voice: voice(singer.voice) }).collect()
    }

    pub fn next_song(&self) -> Option<uk_core::screens::NextSong> {
        let entry = self.queue.first()?;
        let song = &entry.song;
        let named = self.named_of(&entry.named, &entry.who, if song.is_duet { 2 } else { 1 });
        let singers = named
            .into_iter()
            .filter_map(|s| match s.who {
                Holder::Name(name) => Some(name),
                Holder::Voice(id) => self.players.iter().find(|p| p.id == id).map(PlayerConfig::mic_label),
            })
            .collect();
        Some(uk_core::screens::NextSong { title: song.title.clone(), artist: song.artist.clone(), singers })
    }

    fn follow_slots(&mut self) {
        let slots: Vec<i32> = self.players.iter().map(|player| player.id).collect();
        self.floor.set_slots(&slots);
    }

    /// The floor plans the song that comes next: the one on stage, else the first of the queue. Not during a song.
    fn follow_floor(&mut self) {
        self.follow_slots();
        let usable: Vec<i32> = self.players.iter().filter(|p| p.active && p.mic.is_some()).map(|p| p.id).collect();
        self.floor.set_usable(&usable);
        if self.is_singing() {
            return;
        }
        let next = match &self.stage.on {
            Some(on) => Some((on.key, self.named_of(&on.named, &on.who, self.voices_on_stage()), self.voices_on_stage())),
            None => self.queue.first().map(|entry| {
                let voices = if entry.song.is_duet { 2 } else { 1 };
                (entry.id, self.named_of(&entry.named, &entry.who, voices), voices)
            }),
        };
        match next {
            Some((key, named, voices)) => self.floor.prepare(key, named, voices),
            None => self.floor.forget_next(),
        }
    }

    fn at(&self, entry_id: u32) -> Option<usize> {
        self.queue.iter().position(|entry| entry.id == entry_id)
    }

    /// Also the one that waits on the stage: it is unloaded ([`discard_stale_preload`](Self::discard_stale_preload)). False: it
    /// is in neither, or somebody sings it.
    pub fn remove(&mut self, entry_id: u32) -> bool {
        let before = self.queue.len();
        self.queue.retain(|entry| entry.id != entry_id);
        let waited = self.stage.waiting(entry_id).map(|on| on.ahead = true).is_some();
        waited || self.queue.len() < before
    }

    /// In front of another entry; `None`: to the end. False: one of them is gone, and nothing moves.
    pub fn move_before(&mut self, entry_id: u32, before: Option<u32>) -> bool {
        if self.at(entry_id).is_none() || before.is_some_and(|before| self.at(before).is_none()) {
            return false;
        }
        if before != Some(entry_id) {
            let entry = self.at(entry_id).map(|at| self.queue.remove(at));
            let place = before.and_then(|before| self.at(before)).unwrap_or(self.queue.len());
            self.queue.splice(place..place, entry);
        }
        true
    }

    /// To this place, 0 is the next song; a place behind the end is the end.
    pub fn move_to(&mut self, entry_id: u32, place: usize) {
        if let Some(at) = self.at(entry_id) {
            let entry = self.queue.remove(at);
            self.queue.insert(place.min(self.queue.len()), entry);
        }
    }

    /// One up (−1) or down (1).
    pub fn move_by(&mut self, entry_id: u32, places: i32) {
        if let Some(at) = self.at(entry_id) {
            self.move_to(entry_id, at.saturating_add_signed(places as isize));
        }
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }

    /// `entry_id` None: the song on stage, as long as nobody sings it yet.
    pub fn set_who(&mut self, entry_id: Option<u32>, who: Who) -> Result<(), Refused> {
        // The host's choice is the last word: nobody stays named
        if let Some(id) = entry_id {
            return self.set_singers(id, &[], &who.tidy()).then_some(()).ok_or_else(gone);
        }
        let running = self.stage.state.can_stop();
        let on = self.stage.on.as_mut().filter(|_| !running).ok_or_else(gone)?;
        on.who = who.tidy();
        on.named.clear();
        self.follow_floor();
        self.agree();
        Ok(())
    }

    /// From a phone: who sings which part of the duet on stage, by microphone. The singers stay who they are.
    pub fn set_voices(&mut self, choice: &DuetChoice) -> Result<(), Refused> {
        self.follow_floor();
        let part = |mics: &[i32], voice| mics.iter().map(move |mic| (*mic, voice)).collect::<Vec<_>>();
        let voices = [part(&choice.voice1_player_ids, 0), part(&choice.voice2_player_ids, 1)].concat();
        let on = self.stage.on.as_mut().ok_or_else(gone)?;
        let named = self.floor.set_voices(&voices).ok_or_else(gone)?;
        // Ready on the TV, it is still in the queue
        for entry in self.queue.iter_mut().filter(|entry| entry.id == on.key) {
            (entry.named, entry.who) = (named.clone(), Who::default());
        }
        (on.named, on.who) = (named, Who::default());
        self.agree();
        Ok(())
    }

    // --- Requests ---

    /// For the guests' songbook.
    pub fn view<T>(&self, look: impl FnOnce(&PartyView) -> T) -> T {
        let queue = self.queue.iter().map(|entry| QueueRow { entry_id: entry.id.to_string(), song: &entry.song }).collect();
        look(&PartyView { desk: &self.desk, queue, active_index: None, on_stage: self.on_stage(), playback: self.stage.state })
    }

    pub fn with_view<T>(&mut self, ask: impl FnOnce(&mut RequestDesk, QueueView) -> T) -> T {
        let queue: Vec<&str> = self.queue.iter().map(|entry| entry.song.id.as_str()).collect();
        let loaded_song_id = self.stage.on.as_ref().map(|on| on.song.id.as_str());
        ask(&mut self.desk, QueueView { queue: &queue, active_index: None, loaded_song_id })
    }

    fn guest_of(&self, song_id: &str) -> Option<Guest> {
        let queue: Vec<&str> = self.queue.iter().map(|entry| entry.song.id.as_str()).collect();
        let loaded_song_id = self.stage.on.as_ref().map(|on| on.song.id.as_str());
        let view = QueueView { queue: &queue, active_index: None, loaded_song_id };
        self.desk.requester_of(song_id, view).map(|r| Guest { name: r.guest.into(), from_before: r.from_before })
    }

    pub fn request(&mut self, new: NewRequest) -> Result<(), Refused> {
        self.with_view(|desk, view| desk.request(new, Utc::now(), view)).map_err(|refusal| refusal.to_string())
    }

    /// Into the queue.
    pub fn accept(&mut self, request_id: &str, find: impl FnOnce(&str) -> Option<Song>) -> Result<(), Refused> {
        let request = self.desk.waiting().into_iter().find(|request| request.id == request_id).ok_or_else(gone)?;
        let song = find(&request.song_id).ok_or_else(gone)?;
        self.desk.accept(request_id);
        self.enqueue(song, None);
        self.follow_floor();
        Ok(())
    }

    pub fn dismiss(&mut self, request_id: &str) {
        self.desk.dismiss(request_id);
    }

    // --- Stage ---

    /// The song behind `from`, and who would sing it.
    pub fn wanted(&self, from: &LoadFrom, find: impl FnOnce(&str) -> Option<Song>) -> Result<(Song, Who), Refused> {
        let new_songs = || Who::just(&self.new_songs_for);
        match from {
            LoadFrom::Library(song_id) => find(song_id).map(|song| (song, new_songs())),
            LoadFrom::Queue(id) | LoadFrom::Ahead(id) => {
                let entry = &self.queue[self.at(*id).ok_or_else(gone)?];
                // As the library has it now
                Some((find(&entry.song.id).ok_or_else(gone)?, entry.who.clone()))
            }
            LoadFrom::Request(id) => {
                let request = self.desk.waiting().into_iter().find(|request| request.id == *id);
                request.and_then(|request| find(&request.song_id)).map(|song| (song, new_songs()))
            }
        }
        .ok_or_else(gone)
    }

    /// A phone can choose the entry already waiting on the TV. Reloading it would briefly
    /// take Play away between the phone seeing the song and sending its start command.
    pub fn use_preload(&mut self, id: u32) -> bool {
        let Some(at) = self.at(id) else { return false };
        let Some(on) = self.stage.on.as_mut().filter(|on| on.ahead && on.key == id) else { return false };
        let entry = self.queue.remove(at);
        on.ahead = false;
        on.named = entry.named;
        on.who = entry.who;
        self.follow_floor();
        true
    }

    /// Reordering, replacing or deleting the next song also invalidates its automatic preload.
    pub fn discard_stale_preload(&mut self) -> bool {
        let first = self.queue.first().map(|entry| entry.id);
        self.stage.on.take_if(|on| on.ahead && Some(on.key) != first).is_some()
    }

    /// The stage told its state.
    pub fn stage_is(&mut self, state: PlaybackState) {
        let (was, is) = (self.stage.state.can_stop(), state.can_stop());
        let started =
            state == PlaybackState::Playing && !matches!(self.stage.state, PlaybackState::Playing | PlaybackState::Paused);
        let was_counting = self.stage.state == PlaybackState::Countdown;
        self.stage.state = state;
        if !was && is {
            self.taken_back = None;
            if let Some(on) = &mut self.stage.on {
                on.ahead = false;
                self.queue.retain(|entry| entry.id != on.key);
            }
            self.floor.start();
        } else if was && !is {
            if !was_counting {
                self.song_ended_at = Some(Utc::now());
            }
            self.floor.ended();
            // Somebody may have left during the song
            if let Some(on) = &mut self.stage.on {
                on.named.retain(|singer| !matches!(&singer.who, Holder::Name(name) if self.evening.find(name).is_none()));
            }
        }
        if was != is {
            self.touch(Utc::now());
        }
        if started && let Some(plan) = self.floor.plan() {
            let sung: Vec<_> = plan.takes.iter().filter(|t| t.mic.is_some()).map(|t| t.singer.clone()).collect();
            if !sung.is_empty() {
                self.evening.remember_sung(&sung);
                self.new_songs_for.clear();
                for take in plan.takes.clone() {
                    if let Some(mic) = take.mic {
                        self.floor.take(mic, take.singer.who.clone());
                    }
                }
            }
        }
        self.follow_floor();
    }

    /// A phone took the start back, and the stage has the song loaded again: it is the first of the queue, as the same entry
    /// with the same singers, and stays ready on the stage. Twice is as once.
    pub fn start_taken_back(&mut self) {
        // The news of the countdown may still be on its way
        self.stage_is(PlaybackState::Loaded);
        let Some(on) = &mut self.stage.on else { return };
        on.ahead = true;
        let song = Song { notes: None, ..on.song.clone() };
        let entry = Entry { id: on.key, song, who: on.who.clone(), named: on.named.clone() };
        self.taken_back = Some(on.key);
        self.queue.retain(|queued| queued.id != entry.id);
        self.queue.insert(0, entry);
        self.follow_floor();
    }

    /// What is on the stage, by its entry's id.
    pub fn entry_on_stage(&self) -> Option<(u32, &Song)> {
        self.stage.on.as_ref().map(|on| (on.key, &on.song))
    }

    /// Nothing is loading, waiting or sung on the stage, whose own state is `stage`: a song may be loaded ahead. Else that
    /// would take the place of one somebody chose, as the TV asks for it a moment after it saw an empty stage.
    pub fn may_load_ahead(&self, stage: PlaybackState) -> bool {
        self.stage.loading.is_none() && !stage.can_stop() && !(stage == PlaybackState::Loaded && self.stage.on.is_some())
    }

    /// The old song leaves the stage. The ticket is for [`loaded`](Self::loaded): a later load makes it worthless.
    pub fn begin_loading(&mut self, song: &Song) -> Result<u32, Refused> {
        if self.is_singing() {
            return Err(text::get("transport.load_blocked", "A song is playing — stop it (⏹) to load another one"));
        }
        self.stage.on = None;
        let ticket = self.next_id();
        self.stage.loading = Some((ticket, Loading { title: song.title.clone(), artist: song.artist.clone() }));
        Ok(ticket)
    }

    /// The host has changed their mind, or it failed. False: that one no longer loads.
    pub fn end_loading(&mut self, ticket: u32) -> bool {
        self.stage.loading.take_if(|(loading, _)| *loading == ticket).is_some()
    }

    pub fn cancel_loading(&mut self) {
        self.stage.loading = None;
    }

    /// The song is on the stage. False: another one was chosen meanwhile, or none.
    pub fn loaded(&mut self, ticket: u32, song: Song, who: Who, from: &LoadFrom) -> bool {
        if !self.end_loading(ticket) {
            return false;
        }
        let was_chosen = who.voices.is_some();
        let entry = match from {
            LoadFrom::Ahead(id) => {
                // Keep the key even if removed while loading, so discard_stale_preload unloads it.
                let first = self.queue.first().filter(|entry| entry.id == *id);
                Some((*id, first.map(|entry| entry.named.clone()).unwrap_or_default()))
            }
            LoadFrom::Queue(id) => self.at(*id).map(|at| {
                let entry = self.queue.remove(at);
                (entry.id, entry.named)
            }),
            _ => None,
        };
        let (key, named) = entry.unwrap_or((ticket, Vec::new()));
        self.stage.on = Some(OnStage { ahead: matches!(from, LoadFrom::Ahead(_)), key, song, who, named, agreed: None });
        self.follow_floor();
        if was_chosen {
            self.agree();
        }
        if let LoadFrom::Request(id) = from {
            drop(self.desk.accept(id));
        }
        true
    }

    /// Somebody sings, or is about to.
    pub fn is_singing(&self) -> bool {
        self.stage.state.can_stop()
    }

    fn voices_on_stage(&self) -> usize {
        self.stage.on.as_ref().and_then(|on| on.song.notes.as_ref()).map_or(1, Vec::len)
    }

    /// As chosen, whether they have a microphone or not.
    fn singers_on_stage(&self) -> Vec<Singer> {
        self.stage.on.as_ref().map(|on| self.singers_of(&on.who, self.voices_on_stage())).unwrap_or_default()
    }

    /// One lookup for both the between-songs label and the stage's scorer.
    fn lane_difficulty(&self, mic: i32) -> Difficulty {
        let default = self.defaults.difficulty;
        let take = self.floor.plan().and_then(|plan| plan.takes.iter().find(|take| take.mic == Some(mic)));
        take.map_or(default, |take| self.evening.difficulty_of(&take.singer.who, default))
    }

    pub fn lineup(&self) -> Vec<(uk_core::game::Singer, Difficulty)> {
        self.placed()
            .into_iter()
            .map(|Singer { player_id, voice }| (uk_core::game::Singer { player_id, voice }, self.lane_difficulty(player_id)))
            .collect()
    }

    /// Who really sings the song on stage: the plan's singers with a microphone, each on the microphone's lane. Alone in a
    /// duet: both voices.
    pub fn placed(&self) -> Vec<Singer> {
        let (Some(_), Some(plan)) = (&self.stage.on, self.floor.plan()) else { return Vec::new() };
        let lanes: Vec<(i32, Option<usize>)> =
            plan.takes.iter().filter_map(|take| Some((take.mic?, take.singer.voice))).collect();
        let voice = |voice: Option<usize>| match (self.voices_on_stage() > 1, lanes.len()) {
            (false, _) => 0,
            (true, 1) => uk_core::game::duet_voices::BOTH_VOICES,
            (true, _) => voice.unwrap_or_default() as i32,
        };
        lanes.iter().map(|&(mic, v)| Singer { player_id: mic, voice: voice(v) }).collect()
    }

    /// Who sings into which microphone, under which name (`None`: as the microphone): for the lanes' names.
    pub fn lane_names(&self) -> Vec<(i32, Option<String>)> {
        let Some(plan) = self.floor.plan().filter(|_| self.stage.on.is_some()) else { return Vec::new() };
        let name = |who: &Holder| if let Holder::Name(name) = who { Some(name.clone()) } else { None };
        plan.takes.iter().filter_map(|take| Some((take.mic?, name(&take.singer.who)))).collect()
    }

    /// Who sings the song on stage, for phones: [`placed`](Self::placed) with their names. While it runs and after it, an
    /// unnamed voice is there only if it was heard before the start or in the song (`sung_into`): the microphones nobody
    /// named are all in the plan.
    pub fn phone_singers(&self, sung_into: &[i32]) -> Vec<(Singer, Option<String>)> {
        let began = self.is_singing() || self.stage.state == PlaybackState::Score;
        let takes = self.floor.plan().map(|plan| plan.takes.as_slice()).unwrap_or_default();
        let heard = |mic| sung_into.contains(&mic) || takes.iter().any(|take| take.mic == Some(mic) && take.heard);
        let singers = self.placed().into_iter().zip(self.lane_names()).map(|(singer, (_, name))| (singer, name));
        singers.filter(|(singer, name)| !began || name.is_some() || heard(singer.player_id)).collect()
    }

    /// The host has seen who sings which voice of the duet on stage.
    pub fn agree(&mut self) {
        let singers = self.placed();
        if let Some(on) = &mut self.stage.on {
            on.agreed = Some(singers);
        }
    }

    /// None: not a duet. True: nobody said yes to these singers yet, so the host is asked before the song starts.
    pub fn is_duet_open(&self) -> Option<bool> {
        let on = self.stage.on.as_ref().filter(|_| self.voices_on_stage() > 1)?;
        let placed = self.placed();
        Some(!placed.is_empty() && on.agreed.as_ref().is_none_or(|agreed| *agreed != placed))
    }

    /// The song on stage with its notes.
    pub fn on_stage(&self) -> Option<&Song> {
        self.stage.on.as_ref().map(|on| &on.song)
    }

    // --- For the page ---

    /// Whose names and availability [`changed`](Self::changed) needs.
    pub fn song_ids(&self) -> Vec<String> {
        let queued = self.queue.iter().map(|entry| entry.song.id.clone());
        let on_stage = self.stage.on.iter().map(|on| on.song.id.clone());
        queued.chain(on_stage).chain(self.desk.waiting().into_iter().map(|request| request.song_id)).collect()
    }

    /// After every change. `songs`: those of [`song_ids`](Self::song_ids) the library has now, with why they cannot be
    /// loaded.
    pub fn changed(&mut self, songs: &HashMap<String, (Song, Option<String>)>) -> PartyChanged {
        self.revision += 1;
        self.follow_floor();
        self.with_view(|desk, view| desk.observe(view));
        let look = |song: &Song| {
            let known = songs.get(&song.id);
            let shown = known.map_or(song, |(now, _)| now);
            PartySong {
                id: shown.id.clone(),
                title: shown.title.clone(),
                artist: shown.artist.clone(),
                is_duet: shown.is_duet,
                voice_names: std::array::from_fn(|i| shown.voice_name(i).map(str::to_owned)),
                unavailable: known.map_or_else(|| Some(gone()), |(_, why)| why.clone()),
            }
        };
        // The TV shows the preloaded entry on stage already. Phones still address it by queue id.
        let shown = self.stage.on.as_ref().map(|on| on.key);
        let queue = self.queue.iter().filter(|entry| Some(entry.id) != shown).map(|entry| {
            let song = look(&entry.song);
            let singers = self.singers_of(&entry.who, if song.is_duet { 2 } else { 1 });
            let named = entry.named.iter().map(NamedSinger::from).collect();
            QueueEntry { id: entry.id, guest: self.guest_of(&song.id), song, who: entry.who.clone(), singers, named }
        });
        let request = |request: DeskRequest| {
            let unknown = Song { id: request.song_id.clone(), title: request.song_id, ..Song::default() };
            let guest = Guest { name: request.guest, from_before: request.from_before };
            GuestRequest { id: request.id, song: look(&unknown), guest }
        };
        let Stage { state, on, loading } = &self.stage;
        let song = on.as_ref().map(|on| {
            // What it turned out to be, not what its title promised
            PartySong { is_duet: on.song.notes.as_ref().is_some_and(|voices| voices.len() > 1), ..look(&on.song) }
        });
        let stage = StageView {
            state: (*state).into(),
            guest: song.as_ref().and_then(|song| self.guest_of(&song.id)),
            loading: loading.as_ref().map(|(_, loading)| loading.clone()),
            who: on.as_ref().map(|on| on.who.clone()).unwrap_or_default(),
            singers: self.singers_on_stage(),
            can_load: !state.can_stop(),
            song,
        };
        PartyChanged {
            revision: self.revision,
            players: self
                .players
                .iter()
                .map(|p| Player {
                    difficulty: self.lane_difficulty(p.id).into(),
                    id: p.id,
                    color: p.mic_color().key().into(),
                    mark: format!("{:?}", p.mark).to_lowercase(),
                    active: p.active,
                })
                .collect(),
            new_songs_for: if self.new_songs_for.is_empty() {
                self.evening
                    .default_singers(1)
                    .iter()
                    .filter_map(|s| {
                        self.floor.mics().iter().find(|m| m.holder.as_ref().is_some_and(|h| h.is(&s.who))).map(|m| m.mic)
                    })
                    .collect()
            } else {
                self.new_songs_for.clone()
            },
            queue: queue.collect(),
            requests: self.desk.waiting().into_iter().map(request).collect(),
            stage,
            evening: self.evening.all().iter().map(|singer| singer.name.clone()).collect(),
            left_over: self.left_over(),
            floor: self.floor_view(),
            phone_help: self.phone_help(),
        }
    }

    fn phone_help(&self) -> Vec<PhoneHelp> {
        let help = |(client, help, _): &(String, PhoneHelp, Instant)| PhoneHelp {
            name: self.evening.of_phone_own(client).map(|singer| singer.name.clone()),
            ..help.clone()
        };
        self.stuck.iter().map(help).collect()
    }

    /// A phone is in the browser's warning (the browser and the songbook's address), or (`None`) out of it.
    pub fn set_phone_warning(&mut self, client: &str, warning: Option<(&str, &str)>) {
        self.stuck.retain(|(phone, ..)| phone != client);
        if let Some((browser, address)) = warning {
            let help = PhoneHelp { name: None, browser: browser.to_owned(), address: address.to_owned() };
            self.stuck.push((client.to_owned(), help, Instant::now()));
        }
    }

    /// Nobody stands three minutes before a warning: they gave up. `true`: some were dropped.
    pub fn drop_old_warnings(&mut self, now: Instant) -> bool {
        let before = self.stuck.len();
        self.stuck.retain(|(.., since)| now.duration_since(*since) < STUCK_FOR);
        self.stuck.len() != before
    }

    fn floor_view(&self) -> FloorView {
        let mut view = self.floor.view();
        let names = self.voice_names();
        for lane in &mut view.lanes {
            lane.voice_name = lane.voice.and_then(|i| names.get(i as usize).cloned().flatten());
        }
        view.may_start &= !self.defaults.manual_start;
        // Somebody wanted it not to start: the voices around the microphones do not start it either
        view.may_start &= self.taken_back.is_none() || self.taken_back != self.stage.on.as_ref().map(|on| on.key);
        // An automatic start would erase the phone's swap question before it could answer.
        // Manual Start remains available, and a singer without a phone never has to confirm.
        if let Some(check) = self.floor.check() {
            view.may_start &= !check.swaps().any(|swap| match swap.who {
                Holder::Name(name) => self.evening.find(&name).is_some_and(|s| s.client_id.is_some()),
                Holder::Voice(_) => false,
            });
        }
        for mic in &mut view.mics {
            mic.phone = self.phones.iter().any(|slot| slot.mic == mic.mic);
            let player = self.players.iter().find(|player| player.id == mic.mic);
            mic.label = player
                .map_or_else(|| text::format("player.mic_name", "Microphone {0}", &[mic.mic.into()]), PlayerConfig::mic_label);
        }
        view
    }
}

#[cfg(test)]
mod tests {
    use uk_audio::mics::OwnPitch;
    use uk_core::players::{MicBinding, MicChannelSide};
    use uk_core::songs::NoteTrack;
    use uk_store::JsonSettingsStore;
    use uk_store::documents::PlayersDocument;

    use super::*;

    fn song(id: &str) -> Song {
        let voices = if id.starts_with("duet") { 2 } else { 1 };
        Song {
            id: id.into(),
            source_id: "a".into(),
            title: format!("Title of {id}"),
            is_duet: voices == 2,
            notes: Some((0..voices).map(|player| NoteTrack::new(player, Vec::new())).collect()),
            ..Song::default()
        }
    }

    fn find(id: &str) -> Option<Song> {
        (!id.starts_with("gone")).then(|| song(id))
    }

    fn party() -> Party {
        Party::restore(PartyDocument::default(), PlayersDocument::first_start().players, find)
    }

    fn look(party: &mut Party) -> PartyChanged {
        let songs = party.song_ids().into_iter().filter_map(|id| Some((id.clone(), (find(&id)?, None)))).collect();
        party.changed(&songs)
    }

    fn who(singers: &[Singer]) -> Vec<(i32, i32)> {
        singers.iter().map(|s| (s.player_id, s.voice)).collect()
    }

    fn ids(party: &Party) -> Vec<&str> {
        party.queue.iter().map(|entry| entry.song.id.as_str()).collect()
    }

    fn load(party: &mut Party, from: LoadFrom) -> bool {
        let (song, who) = party.wanted(&from, find).unwrap();
        let ticket = party.begin_loading(&song).unwrap();
        party.loaded(ticket, song, who, &from)
    }

    fn set_active(party: &mut Party, id: i32, active: bool) {
        let at = party.players.iter().position(|player| player.id == id).unwrap();
        change_player(party, at, |player| player.active = active);
    }

    fn give_microphones(party: &mut Party) {
        let mut players = party.players.clone();
        for player in &mut players {
            player.mic = Some(MicBinding::new(format!("mic {}", player.id), MicChannelSide::Mono));
        }
        party.set_players(players);
    }

    /// As the desk tells it.
    fn change_player(party: &mut Party, at: usize, change: impl FnOnce(&mut PlayerConfig)) {
        let mut players = party.players.clone();
        change(&mut players[at]);
        party.set_players(players);
    }

    #[test]
    fn songs_are_queued_for_whoever_is_chosen() {
        let mut party = party();
        party.enqueue(song("1"), None);
        party.set_new_songs_for(vec![2]);
        party.enqueue(song("2"), None);
        party.enqueue(song("3"), Some(vec![1]));
        party.enqueue(song("duet"), Some(vec![2, 1]));
        let state = look(&mut party);
        let singers: Vec<_> = state.queue.iter().map(|entry| who(&entry.singers)).collect();
        assert_eq!(singers, [vec![(1, 0), (2, 0)], vec![(2, 0)], vec![(1, 0)], vec![(1, 0), (2, 1)]]);
    }

    #[test]
    fn a_player_who_leaves_is_replaced_by_everyone() {
        let mut party = party();
        set_active(&mut party, 3, true);
        party.enqueue(song("1"), Some(vec![3]));
        party.enqueue(song("2"), Some(vec![2, 3]));
        set_active(&mut party, 3, false);
        let state = look(&mut party);
        assert_eq!(who(&state.queue[0].singers), [(1, 0), (2, 0)]);
        assert_eq!(who(&state.queue[1].singers), [(2, 0)]);
        // Back again, so is the choice
        set_active(&mut party, 3, true);
        assert_eq!(who(&look(&mut party).queue[0].singers), [(3, 0)]);

        set_active(&mut party, 3, false);
        set_active(&mut party, 1, false);
        set_active(&mut party, 2, false);
        assert!(party.available().is_empty());
    }

    #[test]
    fn the_voices_of_a_duet() {
        let mut party = party();
        set_active(&mut party, 3, true);
        party.enqueue(song("duet"), None);
        let id = party.queue[0].id;
        let voices = |voice1: &[i32], voice2: &[i32]| Who {
            players: Vec::new(),
            voices: Some(Voices { voice1: voice1.into(), voice2: voice2.into() }),
        };
        party.set_who(Some(id), voices(&[3], &[1, 2])).unwrap();
        let entry = look(&mut party).queue.remove(0);
        assert_eq!(who(&entry.singers), [(3, 0), (1, 1), (2, 1)]);
        assert_eq!(entry.who.players, [1, 2, 3]);
        party.set_who(Some(id), voices(&[2], &[])).unwrap();
        assert_eq!(who(&look(&mut party).queue[0].singers), [(2, -1)], "alone: both voices");
    }

    #[test]
    fn the_same_song_twice_is_two_entries() {
        let mut party = party();
        for id in ["1", "2", "1"] {
            party.enqueue(song(id), None);
        }
        let last = party.queue[2].id;
        party.move_to(last, 0);
        assert_eq!((ids(&party), party.queue[0].id), (vec!["1", "1", "2"], last));
        party.move_to(last, 99);
        party.remove(last);
        assert_eq!(ids(&party), ["1", "2"]);
    }

    #[test]
    fn a_request_becomes_an_entry_with_its_guest() {
        let mut party = party();
        let ask = |party: &mut Party, song_id| party.request(NewRequest { song_id, guest: "Guest", client_id: "phone" });
        ask(&mut party, "1").unwrap();
        ask(&mut party, "2").unwrap();
        assert_eq!(ask(&mut party, "1").unwrap_err(), "mine");
        let requests = look(&mut party).requests;
        party.accept(&requests[0].id, find).unwrap();
        party.dismiss(&requests[1].id);
        assert!(party.accept(&requests[0].id, find).is_err(), "only once");
        let state = look(&mut party);
        assert!(state.requests.is_empty());
        assert_eq!(state.queue[0].guest, Some(Guest { name: "Guest".into(), from_before: false }));
        assert_eq!(ask(&mut party, "1").unwrap_err(), "queued|1");
    }

    #[test]
    fn sing_now_keeps_the_loaded_entry_playable_and_consumes_it_once() {
        let mut party = party();
        join(&mut party, "Ola");
        add(&mut party, "1", vec![named("Ola")], false).unwrap();
        party.enqueue(song("1"), None);
        let id = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Ahead(id)));
        party.stage_is(PlaybackState::Loaded);
        assert!(!party.use_preload(party.queue[1].id));
        assert!(party.use_preload(id));
        assert!(!party.use_preload(id));
        assert!(!party.discard_stale_preload());
        assert_eq!(party.stage.state, PlaybackState::Loaded);
        assert_eq!(party.stage.on.as_ref().unwrap().named, [named("Ola")]);
        assert_eq!(party.queue.len(), 1);
    }

    #[test]
    fn preloading_preserves_the_phone_entry_until_countdown() {
        let mut party = party();
        join(&mut party, "Ola");
        add(&mut party, "1", vec![named("Ola")], false).unwrap();
        let id = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Ahead(id)));
        party.stage_is(PlaybackState::Loaded);
        assert!(look(&mut party).queue.is_empty(), "the TV already shows it on stage");
        assert_eq!(party.queue_singers()[&id.to_string()], [named("Ola")]);
        assert!(party.wanted(&LoadFrom::Queue(id), find).is_ok());
        party.stage_is(PlaybackState::Countdown);
        assert!(party.queue.is_empty());
    }

    #[test]
    fn a_song_is_not_loaded_ahead_over_one_somebody_chose() {
        let mut party = party();
        party.enqueue(song("1"), None);
        assert!(party.may_load_ahead(PlaybackState::Idle));
        let ticket = party.begin_loading(&song("2")).unwrap();
        assert!(!party.may_load_ahead(PlaybackState::Idle), "it loads");
        let from = LoadFrom::Library("2".into());
        assert!(party.loaded(ticket, song("2"), Who::default(), &from));
        assert!(!party.may_load_ahead(PlaybackState::Loaded), "it waits");
        assert!(!party.may_load_ahead(PlaybackState::Countdown), "it starts");
        assert!(party.may_load_ahead(PlaybackState::Score), "it was sung");
    }

    #[test]
    fn moving_another_song_to_the_front_cancels_only_automatic_preloads() {
        let mut party = party();
        party.enqueue(song("1"), None);
        party.enqueue(song("2"), None);
        let (one, two) = (party.queue[0].id, party.queue[1].id);
        assert!(load(&mut party, LoadFrom::Ahead(one)));
        assert!(!party.discard_stale_preload());
        party.move_to(two, 0);
        assert!(party.discard_stale_preload());
        assert_eq!(ids(&party), ["2", "1"]);
        assert!(load(&mut party, LoadFrom::Queue(one)));
        assert!(!party.discard_stale_preload());
    }

    #[test]
    fn a_song_goes_from_the_queue_over_the_stage() {
        let mut party = party();
        party.enqueue(song("1"), Some(vec![2]));
        party.enqueue(song("2"), None);
        let first = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Queue(first)));
        assert_eq!(ids(&party), ["2"], "the queue is what is still to come");
        assert_eq!(who(&look(&mut party).stage.singers), [(2, 0)]);

        party.stage_is(PlaybackState::Playing);
        assert!(party.is_singing());
        let second = party.queue[0].id;
        assert!(party.begin_loading(&song("2")).is_err(), "nothing pushes a singer off the stage");
        assert!(party.set_who(None, Who::default()).is_err());
        assert!(!look(&mut party).stage.can_load);

        party.stage_is(PlaybackState::Score);
        assert!(load(&mut party, LoadFrom::Queue(second)));
        assert_eq!(who(&look(&mut party).stage.singers), [(1, 0), (2, 0)]);
    }

    #[test]
    fn who_sings_has_a_microphone() {
        let mut party = party();
        assert!(load(&mut party, LoadFrom::Library("1".into())));
        assert_eq!(who(&party.placed()), [], "no microphones yet");
        give_microphones(&mut party);
        assert_eq!(who(&party.placed()), [(1, 0), (2, 0)], "player 3 is not set up");
        change_player(&mut party, 0, |player| player.mic = None);
        assert_eq!(who(&party.placed()), [(2, 0)]);
    }

    #[test]
    fn a_duet_asks_again_when_its_singers_change() {
        let mut party = party();
        give_microphones(&mut party);
        assert!(load(&mut party, LoadFrom::Library("1".into())));
        assert_eq!(party.is_duet_open(), None);
        assert!(load(&mut party, LoadFrom::Library("duet".into())));
        assert_eq!(party.is_duet_open(), Some(true), "nobody chose the voices");
        party.agree();
        assert_eq!(party.is_duet_open(), Some(false));
        change_player(&mut party, 1, |player| player.mic = None);
        assert_eq!(party.is_duet_open(), Some(true), "player 2 lost their microphone");

        // Chosen in the queue already
        let mic = party.players[0].mic.clone();
        change_player(&mut party, 1, |player| player.mic = mic);
        let voices = Some(Voices { voice1: vec![2], voice2: vec![1] });
        party.enqueue(song("duet"), None);
        let id = party.queue[0].id;
        party.set_who(Some(id), Who { players: Vec::new(), voices }).unwrap();
        assert!(load(&mut party, LoadFrom::Queue(id)));
        assert_eq!(party.is_duet_open(), Some(false));
    }

    #[test]
    fn of_two_loads_the_later_one_counts() {
        let mut party = party();
        party.enqueue(song("1"), None);
        let first = party.begin_loading(&song("1")).unwrap();
        let second = party.begin_loading(&song("2")).unwrap();
        let from = LoadFrom::Queue(party.queue[0].id);
        assert!(!party.loaded(first, song("1"), Who::default(), &from));
        assert_eq!(ids(&party), ["1"], "it is still to come");
        party.cancel_loading();
        assert!(!party.loaded(second, song("2"), Who::default(), &LoadFrom::Library("2".into())));
        let stage = look(&mut party).stage;
        assert_eq!((stage.song, stage.loading), (None, None));
    }

    #[test]
    fn everything_is_there_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let store = JsonSettingsStore::new(folder.path());
        let mut party = party();
        for id in ["1", "gone", "duet"] {
            party.enqueue(song(id), None);
        }
        let duet = party.queue[2].id;
        let voices = Voices { voice1: vec![2], voice2: vec![1] };
        party.set_who(Some(duet), Who { players: Vec::new(), voices: Some(voices) }).unwrap();
        for id in ["2", "3"] {
            party.request(NewRequest { song_id: id, guest: "Guest", client_id: "phone" }).unwrap();
        }
        let request = look(&mut party).requests[0].id.clone();
        party.accept(&request, find).unwrap();
        party.set_new_songs_for(vec![1]);
        let saved = party.to_save();
        saved.save(&store).unwrap();

        let mut again = Party::restore(PartyDocument::load(&store), party.players.clone(), find);
        assert_eq!(ids(&again), ["1", "duet", "2"]);
        let state = look(&mut again);
        assert_eq!(who(&state.queue[1].singers), [(2, 0), (1, 1)]);
        assert_eq!(state.queue[2].guest, Some(Guest { name: "Guest".into(), from_before: true }));
        assert_eq!((state.requests.len(), state.requests[0].guest.from_before), (1, true));
        assert_eq!(state.new_songs_for, [1]);
        // The core's part of the file is a party by itself
        let theirs = <SavedParty as Document>::load(&store);
        assert_eq!((theirs.queue.len(), theirs.queue[3].guest.as_deref()), (4, Some("Guest")));
    }

    fn held(mic: i32) -> VoiceEvent {
        VoiceEvent::Heard { player_id: mic, level_db: -20.0, lead_db: Some(20.0), rise_db: None, own_pitch: OwnPitch::No }
    }

    #[test]
    fn result_follows_the_queue_and_chosen_singers() {
        let mut party = party();
        assert!(party.next_song().is_none());
        join(&mut party, "Anna");
        add(&mut party, "3", vec![named("Anna")], false).unwrap();
        let next = party.next_song().unwrap();
        assert_eq!(next.singers, ["Anna"]);
        assert_eq!(next.title, song("3").title);
        party.remove(party.queue[0].id);
        assert!(party.next_song().is_none());
    }

    fn named(name: &str) -> NextSinger {
        NextSinger { who: Holder::Name(name.into()), voice: None }
    }

    fn join(party: &mut Party, name: &str) {
        party.change_singers(SingerChange::Join { client_id: format!("phone of {name}"), name: name.into() }).unwrap();
    }

    fn add(party: &mut Party, song_id: &str, singers: Vec<NextSinger>, next: bool) -> Result<(), QueueRefused> {
        let add = QueueAdd { song_id: song_id.into(), singers, next, client_id: "phone".into() };
        party.add_from_phone(song(song_id), &add).map(drop)
    }

    #[test]
    fn a_phone_queues_a_song_for_tonights_singers() {
        let mut party = party();
        give_microphones(&mut party);
        assert_eq!(add(&mut party, "1", vec![named("Ola")], false), Err(QueueRefused::UnknownSinger("Ola".into())));
        join(&mut party, "Ola");
        join(&mut party, "Ben");
        add(&mut party, "1", vec![named("ola")], false).unwrap();
        add(&mut party, "2", vec![named("Ben")], true).unwrap();
        assert_eq!(
            add(&mut party, "3", vec![NextSinger { who: Holder::Voice(9), voice: None }], false),
            Err(QueueRefused::UnknownMic(9))
        );
        let state = look(&mut party);
        assert_eq!(state.evening, ["Ola", "Ben"]);
        assert_eq!(ids(&party), ["2", "1"], "next goes first");
        assert_eq!(state.queue[1].named, [NamedSinger { who: FloorWho::Name("Ola".into()), voice: None }], "spelt as she joined");

        // The plan of the first of the queue: Ben takes the microphone free the longest
        assert_eq!(state.floor.lanes.len(), 1);
        assert_eq!((state.floor.lanes[0].who.clone(), state.floor.lanes[0].mic), (FloorWho::Name("Ben".into()), Some(1)));
        // Kept over a restart, names and all
        let again = Party::restore(party.to_save(), party.players.clone(), find);
        assert_eq!(again.queue[1].named, [named("Ola")]);
    }

    #[test]
    fn the_host_names_singers_for_a_new_song_and_for_one_in_the_queue() {
        let mut party = party();
        give_microphones(&mut party);
        join(&mut party, "Ola");
        join(&mut party, "Ben");
        let by = |names: &[&str], next| QueueAdd {
            song_id: String::new(),
            singers: names.iter().map(|name| named(name)).collect(),
            next,
            client_id: String::new(),
        };
        let one = party.name_singers(song("1"), None, &by(&["Ola"], false)).unwrap();
        party.name_singers(song("2"), None, &by(&["Ben"], true)).unwrap();
        assert_eq!(ids(&party), ["2", "1"]);
        assert_eq!(party.name_singers(song("1"), Some(one), &by(&["Ben", "Ola"], false)), Ok(one));
        assert_eq!(party.queue[1].named, [named("Ben"), named("Ola")]);
        assert_eq!(ids(&party), ["2", "1"], "it keeps its place");
        assert_eq!(party.name_singers(song("1"), Some(99), &by(&["Ola"], false)), Err(QueueRefused::UnknownSong));
        assert_eq!(party.name_singers(song("1"), None, &by(&["Eva"], false)), Err(QueueRefused::UnknownSinger("Eva".into())));
    }

    #[test]
    fn a_swap_for_a_singer_without_a_phone_still_starts_the_song() {
        let mut party = party();
        give_microphones(&mut party);
        party.change_singers(SingerChange::Add { name: "Ola".into() }).unwrap();
        add(&mut party, "1", vec![named("Ola")], false).unwrap();
        let id = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Ahead(id)));
        assert!(party.hear(&held(2)));
        assert!(look(&mut party).floor.may_start);
    }

    #[test]
    fn the_song_starts_when_its_singers_were_heard_and_they_sing_under_their_names() {
        let mut party = party();
        give_microphones(&mut party);
        join(&mut party, "Ola");
        add(&mut party, "1", vec![named("Ola")], false).unwrap();
        let first = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Queue(first)));
        assert!(!look(&mut party).floor.may_start);
        assert!(party.hear(&held(2)), "nobody planned 2, and only one microphone was silent: Ola took that one");
        assert!(!look(&mut party).floor.may_start, "Ola's phone can answer the swap");
        party.mic_command(MicCommand::Mine { who: Holder::Name("Ola".into()) }).unwrap();
        assert!(look(&mut party).floor.may_start);
        assert_eq!(who(&party.placed()), [(2, 0)]);
        assert_eq!(party.lane_names(), [(2, Some("Ola".into()))]);

        party.stage_is(PlaybackState::Countdown);
        party.stage_is(PlaybackState::Playing);
        assert!(!party.hear(&held(1)), "nothing changes during a song");
        assert_eq!(who(&party.placed()), [(2, 0)]);
        party.stage_is(PlaybackState::Score);

        let folder = tempfile::tempdir().unwrap();
        let store = JsonSettingsStore::new(folder.path());
        party.to_save().save(&store).unwrap();
        let mut party = Party::restore(PartyDocument::load(&store), party.players.clone(), find);
        assert_eq!(look(&mut party).new_songs_for, [2]);
        // A restart keeps both the previous singer and the microphone she held.
        party.enqueue(song("duet"), None);
        let second = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Queue(second)));
        assert_eq!(party.lane_names(), [(2, Some("Ola".into()))]);
        let floor = look(&mut party).floor;
        assert_eq!(floor.lanes[0].voice, Some(0));
        assert!(floor.lanes[0].keeps);
        party.hear(&held(2));
        assert!(look(&mut party).floor.may_start);
    }

    #[test]
    fn a_start_taken_back_is_the_first_of_the_queue_again_with_its_singers() {
        for from in [LoadFrom::Ahead, LoadFrom::Queue] {
            for hears_of_the_countdown in [true, false] {
                let mut party = an_evening();
                let first = party.queue[0].id;
                assert!(load(&mut party, from(first)));
                party.stage_is(PlaybackState::Loaded);
                if hears_of_the_countdown {
                    party.stage_is(PlaybackState::Countdown);
                    assert_eq!(ids(&party), ["2", "3"]);
                }
                let other = party.queue.last().unwrap().id;
                party.move_to(other, 0);
                party.start_taken_back();
                party.start_taken_back();
                party.stage_is(PlaybackState::Loaded);
                assert_eq!((ids(&party), party.queue[0].id), (vec!["1", "3", "2"], first));
                assert_eq!(party.queue[0].named, [named("Ola")]);
                assert!(!party.discard_stale_preload(), "it stays ready");
                assert_eq!(party.song_ended_at(), None, "nobody sang");

                // The voices around the microphones do not start it again, a hand does
                party.hear(&held(1));
                party.hear(&held(2));
                assert!(!look(&mut party).floor.may_start);
                party.stage_is(PlaybackState::Countdown);
                party.stage_is(PlaybackState::Playing);
                party.stage_is(PlaybackState::Score);
                assert_eq!(ids(&party), ["3", "2"]);
                assert!(party.song_ended_at().is_some());
                party.end_evening();
                assert_eq!(party.song_ended_at(), None);
            }
        }
    }

    #[test]
    fn undo_removes_an_entry_also_from_the_stage_but_not_from_under_a_singer() {
        let mut party = an_evening();
        let (first, second) = (party.queue[0].id, party.queue[1].id);
        assert!(party.remove(second) && !party.remove(second));
        assert!(load(&mut party, LoadFrom::Queue(first)));
        party.stage_is(PlaybackState::Loaded);
        assert!(party.remove(first) && party.discard_stale_preload(), "it waited there");

        let mut party = an_evening();
        let first = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Queue(first)));
        party.stage_is(PlaybackState::Playing);
        assert!(!party.remove(first) && !party.discard_stale_preload());
    }

    #[test]
    fn a_song_is_put_in_front_of_another() {
        let mut party = an_evening();
        let [one, two, three] = [0, 1, 2].map(|at| party.queue[at].id);
        assert!(party.move_before(three, Some(one)));
        assert_eq!(ids(&party), ["3", "1", "2"]);
        assert!(party.move_before(three, None));
        assert!(party.move_before(one, Some(one)));
        assert_eq!(ids(&party), ["1", "2", "3"]);
        assert!(party.move_before(one, Some(three)));
        assert_eq!(ids(&party), ["2", "1", "3"]);
        assert!(!party.move_before(two, Some(99)) && !party.move_before(99, None));
        assert_eq!(ids(&party), ["2", "1", "3"]);
    }

    #[test]
    fn during_a_song_phones_know_the_plan_of_the_next() {
        let mut party = an_evening();
        let first = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Queue(first)));
        party.stage_is(PlaybackState::Loaded);
        assert_eq!(party.microphones().after_this, None);
        party.stage_is(PlaybackState::Playing);
        let said = party.microphones();
        assert_eq!(said.next, None);
        let promised = said.after_this.unwrap().check.plan;
        party.stage_is(PlaybackState::Score);
        let second = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Queue(second)));
        assert_eq!(party.floor.plan(), Some(&promised), "and it comes so");
    }

    /// (microphone, voice, name) of everybody a phone sees singing.
    fn lanes(party: &Party, sung_into: &[i32]) -> Vec<(i32, i32, Option<String>)> {
        party.phone_singers(sung_into).into_iter().map(|(singer, name)| (singer.player_id, singer.voice, name)).collect()
    }

    #[test]
    fn a_plan_says_which_entry_it_is_for() {
        let mut party = an_evening();
        let [first, second] = [0, 1].map(|at| party.queue[at].id.to_string());
        let on_stage = |party: &Party| party.entry_on_stage().unwrap().0.to_string();
        party.follow_floor();
        assert_eq!(party.microphones().phone_plan().unwrap().entry_id, first, "nothing is on the stage");
        let id = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Queue(id)));
        party.stage_is(PlaybackState::Loaded);
        assert_eq!((party.microphones().phone_plan().unwrap().entry_id, on_stage(&party)), (first.clone(), first.clone()));
        party.stage_is(PlaybackState::Playing);
        let said = party.microphones();
        assert_eq!((said.phone_plan(), said.phone_plan_after().unwrap().entry_id), (None, second));
        party.stage_is(PlaybackState::Score);
        assert_eq!(party.microphones().phone_plan().unwrap().entry_id, first, "still of the song just sung");

        // Never queued
        assert!(load(&mut party, LoadFrom::Library("9".into())));
        assert_eq!(party.microphones().phone_plan().unwrap().entry_id, on_stage(&party));
    }

    #[test]
    fn phones_see_who_really_sings_under_their_names() {
        let mut party = an_evening();
        let [first, second] = [0, 1].map(|at| party.queue[at].id);
        assert!(lanes(&party, &[]).is_empty(), "nothing is on the stage");
        assert!(load(&mut party, LoadFrom::Queue(second)));
        let both = [(2, 0, Some("Ola".into())), (1, 0, Some("Ben".into()))];
        for state in [PlaybackState::Loaded, PlaybackState::Countdown, PlaybackState::Playing, PlaybackState::Score] {
            party.stage_is(state);
            assert_eq!(lanes(&party, &[]), both, "{state:?}");
        }
        assert!(load(&mut party, LoadFrom::Queue(first)));
        assert_eq!(lanes(&party, &[]), both[..1]);
    }

    #[test]
    fn an_unnamed_microphone_sings_only_if_it_was_heard() {
        let mut party = party();
        give_microphones(&mut party);
        assert!(load(&mut party, LoadFrom::Library("1".into())));
        party.stage_is(PlaybackState::Loaded);
        assert_eq!(lanes(&party, &[]), [(1, 0, None), (2, 0, None)], "either may be taken");
        party.hear(&held(2));
        party.stage_is(PlaybackState::Countdown);
        assert_eq!(lanes(&party, &[]), [(2, 0, None)], "heard before the start");
        party.stage_is(PlaybackState::Playing);
        assert_eq!(lanes(&party, &[]), [(2, 0, None)]);
        assert_eq!(lanes(&party, &[1]), [(1, 0, None), (2, 0, None)], "heard in the song");
        party.stage_is(PlaybackState::Score);
        assert_eq!(lanes(&party, &[1]), [(1, 0, None)]);
    }

    #[test]
    fn a_swap_of_the_voices_keeps_the_singers() {
        let mut party = an_evening();
        let voiced = |name: &str, voice| NextSinger { voice: Some(voice), ..named(name) };
        add(&mut party, "duet", vec![voiced("Ola", 0), voiced("Ben", 1)], true).unwrap();
        let duet = party.queue[0].id;
        let swap = DuetChoice { voice1_player_ids: vec![1], voice2_player_ids: vec![2] };
        assert!(party.set_voices(&swap).is_err(), "nothing is on the stage");
        assert!(load(&mut party, LoadFrom::Ahead(duet)));
        party.stage_is(PlaybackState::Loaded);
        party.hear(&held(2));
        assert_eq!(lanes(&party, &[]), [(2, 0, Some("Ola".into())), (1, 1, Some("Ben".into()))]);

        party.set_voices(&swap).unwrap();
        let swapped = [(2, 1, Some("Ola".into())), (1, 0, Some("Ben".into()))];
        assert_eq!(lanes(&party, &[]), swapped);
        assert_eq!(who(&party.placed()), [(2, 1), (1, 0)], "what the stage scores");
        assert_eq!(party.is_duet_open(), Some(false));
        party.follow_floor();
        assert!(party.floor.plan().unwrap().takes[0].heard, "Ola need not be heard again");
        // The phone's Start takes the singers from the queue
        assert!(party.use_preload(duet));
        assert_eq!(lanes(&party, &[]), swapped);
        party.stage_is(PlaybackState::Countdown);
        assert!(party.set_voices(&swap).is_err(), "too late");
        party.stage_is(PlaybackState::Playing);
        assert_eq!(lanes(&party, &[]), swapped);
    }

    #[test]
    fn a_swap_among_unnamed_microphones() {
        let mut party = party();
        give_microphones(&mut party);
        assert!(load(&mut party, LoadFrom::Library("duet".into())));
        party.stage_is(PlaybackState::Loaded);
        assert_eq!(lanes(&party, &[]), [(1, 0, None), (2, 1, None)]);
        party.set_voices(&DuetChoice { voice1_player_ids: vec![2], voice2_player_ids: vec![1] }).unwrap();
        give_microphones(&mut party);
        assert_eq!(lanes(&party, &[]), [(1, 1, None), (2, 0, None)]);
        assert!(load(&mut party, LoadFrom::Library("1".into())));
        assert!(party.set_voices(&DuetChoice::solo(1)).is_err(), "not a duet");
    }

    fn planned(party: &Party) -> Vec<NextSinger> {
        party.floor.plan().unwrap().takes.iter().map(|take| take.singer.clone()).collect()
    }

    #[test]
    fn others_sing_a_queued_song_that_the_tv_has_ready() {
        let mut party = an_evening();
        let (first, second) = (party.queue[0].id, party.queue[1].id);
        party.name_queued(second, &[named("ben")]).unwrap();
        assert_eq!((ids(&party), &party.queue[1].named), (vec!["1", "2", "3"], &vec![named("Ben")]), "in its place");
        assert_eq!(party.name_queued(first, &[named("Zosia")]), Err(QueueRefused::UnknownSinger("Zosia".into())));
        assert_eq!(party.name_queued(first, &[]), Err(QueueRefused::Singers));
        assert_eq!(party.name_queued(9999, &[named("Ben")]), Err(QueueRefused::UnknownSong));

        // Ready on the TV, still in the queue, and started there
        assert!(load(&mut party, LoadFrom::Ahead(first)));
        party.stage_is(PlaybackState::Loaded);
        party.name_queued(first, &[named("Ben")]).unwrap();
        assert_eq!(planned(&party), [named("Ben")]);
        party.stage_is(PlaybackState::Countdown);
        assert_eq!(planned(&party), [named("Ben")]);
        assert_eq!(ids(&party), ["2", "3"]);
        for state in [PlaybackState::Countdown, PlaybackState::Playing, PlaybackState::Score] {
            party.stage_is(state);
            assert_eq!(party.name_queued(first, &[named("Ola")]), Err(QueueRefused::UnknownSong), "{state:?}");
            assert_eq!(party.stage.on.as_ref().unwrap().named, [named("Ben")]);
        }

        // "Sing it now": no longer in the queue, but its singers are still awaited
        assert!(load(&mut party, LoadFrom::Queue(second)));
        party.stage_is(PlaybackState::Loaded);
        party.name_queued(second, &[named("Ola"), named("Ben")]).unwrap();
        assert_eq!(planned(&party), [named("Ola"), named("Ben")]);
    }

    #[test]
    fn the_hosts_choice_reaches_the_song_the_tv_has_ready() {
        let mut party = an_evening();
        let first = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Ahead(first)));
        party.stage_is(PlaybackState::Loaded);
        let add = QueueAdd { song_id: "1".into(), singers: vec![named("Ben")], next: false, client_id: String::new() };
        assert_eq!(party.name_singers(song("1"), Some(first), &add), Ok(first));
        assert_eq!(planned(&party), [named("Ben")]);
        party.set_who(Some(first), Who::just(&[2])).unwrap();
        party.stage_is(PlaybackState::Countdown);
        assert_eq!(planned(&party), [NextSinger { who: Holder::Voice(2), voice: None }]);
    }

    #[test]
    fn a_duet_that_was_agreed_asks_again_when_others_sing_it() {
        let mut party = an_evening();
        let voiced = |name: &str, voice| NextSinger { voice: Some(voice), ..named(name) };
        add(&mut party, "duet", vec![voiced("Ola", 0), voiced("Ben", 1)], true).unwrap();
        let duet = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Ahead(duet)));
        party.stage_is(PlaybackState::Loaded);
        party.agree();
        assert_eq!(party.is_duet_open(), Some(false));
        party.name_queued(duet, &[voiced("Ola", 1), voiced("Ben", 0)]).unwrap();
        assert_eq!(party.is_duet_open(), Some(true));
        assert_eq!(party.name_queued(duet, &[named("Ola")]), Err(QueueRefused::Singers), "a voice for everybody");
    }

    #[test]
    fn a_song_that_was_made_is_for_the_singers_chosen_meanwhile() {
        let mut party = an_evening();
        let made = |party: &mut Party, id: &str, order: &str| {
            party.queue_ordered(song(id), order, "phone of Ola", "Ola")?;
            Ok::<_, QueueRefused>(party.queue.last().unwrap().named.clone())
        };
        join(&mut party, "Jan");
        party.name_ordered("a", "phone of Ola", &[]).unwrap();
        assert_eq!(party.ordered("a"), ["Ola", "Ben", "Jan"].map(named), "everybody");
        party.name_ordered("a", "phone of Ola", &[named("Ben"), named("Jan"), named("Ola")]).unwrap();
        assert_eq!(party.name_ordered("a", "phone of Ola", &[named("Zosia")]), Err(QueueRefused::UnknownSinger("Zosia".into())));
        // One has another name now, one has left
        party.change_singers(SingerChange::Rename { old: "Ben".into(), new: "Benek".into() }).unwrap();
        party.change_singers(SingerChange::Remove { name: "Jan".into() }).unwrap();
        assert_eq!(made(&mut party, "4", "a").unwrap(), [named("Benek"), named("Ola")]);
        assert!(party.ordered("a").is_empty());

        party.name_ordered("b", "phone of Ola", &[named("Ola"), named("Benek")]).unwrap();
        let voices: Vec<_> = made(&mut party, "duet", "b").unwrap().iter().map(|singer| singer.voice).collect();
        assert_eq!(voices, [Some(0), Some(1)]);

        // Nobody left of them: for the phone that ordered it, if it is still there
        party.name_ordered("c", "phone of Ola", &[named("Benek")]).unwrap();
        party.change_singers(SingerChange::Remove { name: "Benek".into() }).unwrap();
        assert_eq!(made(&mut party, "5", "c").unwrap(), [named("Ola")]);
        party.name_ordered("d", "phone of Ola", &[]).unwrap();
        party.end_evening();
        assert_eq!(made(&mut party, "6", "d"), Err(QueueRefused::UnknownSinger("Ola".into())));
        assert!(party.queue.is_empty());
    }

    #[test]
    fn levels_follow_the_singers_and_fall_back_to_the_household_setting() {
        let mut party = party();
        give_microphones(&mut party);
        party.defaults.difficulty = Difficulty::Medium;
        join(&mut party, "Ola");
        join(&mut party, "Ben");
        let hard = SingerChange::Difficulty { name: "Ben".into(), difficulty: Some(Difficulty::Hard) };
        party.change_singers(hard).unwrap();
        party.mic_command(MicCommand::Take { mic: 1, who: Holder::Name("Ben".into()) }).unwrap();
        add(&mut party, "1", vec![named("Ola"), named("Ben")], false).unwrap();
        let id = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Ahead(id)));
        let levels: Vec<_> = party.lineup().into_iter().map(|(s, level)| (s.player_id, level)).collect();
        assert_eq!(levels, [(2, Difficulty::Medium), (1, Difficulty::Hard)]);
        assert_eq!(look(&mut party).players[0].difficulty, mirrors::Difficulty::Hard);
        party.change_singers(SingerChange::Difficulty { name: "Ben".into(), difficulty: None }).unwrap();
        assert_eq!(party.lane_difficulty(1), Difficulty::Medium);
        assert!(load(&mut party, LoadFrom::Library("2".into())));
        assert!(party.lineup().iter().all(|(_, d)| *d == Difficulty::Medium));
    }

    #[test]
    fn changing_difficulty_keeps_the_microphone_and_queue_entry() {
        let mut party = party();
        give_microphones(&mut party);
        join(&mut party, "Ola");
        add(&mut party, "1", vec![named("Ola")], false).unwrap();
        party.mic_command(MicCommand::Take { mic: 2, who: Holder::Name("Ola".into()) }).unwrap();
        let difficulty = Some(uk_core::game::Difficulty::Hard);
        party.change_singers(SingerChange::Difficulty { name: "ola".into(), difficulty }).unwrap();
        assert_eq!(party.evening().find("Ola").unwrap().difficulty, difficulty);
        assert_eq!(party.queue[0].named, [named("Ola")]);
        assert_eq!(party.microphones().now[1].holder, Some(Holder::Name("Ola".into())));
    }

    #[test]
    fn a_new_name_follows_the_singer_and_one_who_leaves_puts_the_microphone_down() {
        let mut party = party();
        give_microphones(&mut party);
        join(&mut party, "Ola");
        add(&mut party, "1", vec![named("Ola")], false).unwrap();
        party.mic_command(MicCommand::Take { mic: 2, who: Holder::Name("ola".into()) }).unwrap();
        assert_eq!(party.microphones().now[1].holder, Some(Holder::Name("Ola".into())));

        let renamed = party.change_singers(SingerChange::Join { client_id: "phone of Ola".into(), name: "Olga".into() });
        assert_eq!(renamed, Ok("Olga".into()));
        assert_eq!(party.queue[0].named, [named("Olga")]);
        assert_eq!(party.microphones().now[1].holder, Some(Holder::Name("Olga".into())));
        assert_eq!(party.microphones().next.unwrap().plan.takes[0].singer.who, Holder::Name("Olga".into()));

        party.change_singers(SingerChange::Remove { name: "olga".into() }).unwrap();
        assert_eq!(party.microphones().now[1].holder, None);
    }

    #[test]
    fn a_voice_named_on_a_phone_sings_under_that_name() {
        let mut party = party();
        give_microphones(&mut party);
        add(&mut party, "1", vec![NextSinger { who: Holder::Voice(1), voice: None }], false).unwrap();
        assert_eq!(party.mic_command(MicCommand::Name { mic: 3, name: "Ben".into() }), Err(MicRefused::UnknownMic(3)));
        party.mic_command(MicCommand::Name { mic: 1, name: "Ben".into() }).unwrap();
        assert_eq!(look(&mut party).evening, ["Ben"], "a new name joins without a phone");
        assert_eq!(party.queue[0].named, [named("Ben")]);
        assert_eq!(party.microphones().next.unwrap().plan.takes[0].singer.who, Holder::Name("Ben".into()));
        assert_eq!(party.mic_command(MicCommand::Mine { who: Holder::Name("Ben".into()) }), Err(MicRefused::NoSwap));
    }

    #[test]
    fn a_free_microphone_is_given_to_somebody_else_before_between_and_during_songs() {
        let mut party = party();
        give_microphones(&mut party);
        join(&mut party, "Ola");
        let give = |party: &mut Party, mic: i32, name: &str| party.mic_command(MicCommand::Give { mic, name: name.into() });
        let holders = |party: &Party| party.microphones().now.iter().map(|m| m.holder.clone()).collect::<Vec<_>>();
        let held_by = |name: &str| Some(Holder::Name(name.into()));

        // Before a song: somebody without a phone, who joins, then somebody with one.
        give(&mut party, 1, "Zosia").unwrap();
        give(&mut party, 2, "ola").unwrap();
        assert_eq!(party.evening().find("Zosia").map(|s| s.client_id.is_some()), Some(false));
        assert_eq!(holders(&party)[..2], [held_by("Zosia"), held_by("Ola")]);

        // Between songs, with a plan: who holds another one moves, and the old one is free.
        add(&mut party, "1", vec![named("Zosia")], false).unwrap();
        party.change_singers(SingerChange::Remove { name: "Ola".into() }).unwrap();
        give(&mut party, 2, "Zosia").unwrap();
        assert_eq!(holders(&party)[..2], [None, held_by("Zosia")]);
        assert_eq!(party.microphones().next.unwrap().plan.takes[0].mic, Some(2));

        // During the song: the free one goes to Ben, the song goes on with Zosia's.
        let id = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Ahead(id)));
        let singing = party.floor.singing();
        give(&mut party, 1, "Ben").unwrap();
        assert_eq!(holders(&party)[..2], [held_by("Ben"), held_by("Zosia")]);
        assert_eq!(party.floor.singing(), singing);
    }

    fn at(minutes: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + 60 * minutes, 0).unwrap()
    }

    /// Two names, one with a microphone, and three songs: Ola's, both's, and one for whoever holds a microphone.
    fn an_evening() -> Party {
        let mut party = party();
        give_microphones(&mut party);
        for name in ["Ola", "Ben"] {
            join(&mut party, name);
        }
        party.mic_command(MicCommand::Take { mic: 2, who: Holder::Name("Ola".into()) }).unwrap();
        add(&mut party, "1", vec![named("Ola")], false).unwrap();
        add(&mut party, "2", vec![named("Ola"), named("Ben")], false).unwrap();
        party.enqueue(song("3"), None);
        party
    }

    fn remove(party: &mut Party, name: &str) {
        party.change_singers(SingerChange::Remove { name: name.into() }).unwrap();
    }

    #[test]
    fn the_end_of_the_evening_empties_names_microphones_queue_and_requests() {
        let mut party = an_evening();
        party.request(NewRequest { song_id: "4", guest: "Guest", client_id: "phone" }).unwrap();
        party.evening.remember_sung(&[named("Ola")]);
        party.set_new_songs_for(vec![1]);
        let first = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Queue(first)));
        assert!(look(&mut party).left_over);

        party.end_evening();

        assert!(party.discard_stale_preload(), "the song that waited on the stage goes");
        let state = look(&mut party);
        assert!(!state.left_over);
        assert!(state.evening.is_empty() && state.queue.is_empty() && state.requests.is_empty() && state.stage.song.is_none());
        assert!(state.new_songs_for.is_empty() && state.floor.mics.iter().all(|mic| mic.holder.is_none()));
        assert!(party.evening.default_singers(1).is_empty());
        // Also after a restart
        let mut again = Party::restore(party.to_save(), party.players.clone(), find);
        assert!(!look(&mut again).left_over);
    }

    #[test]
    fn names_and_a_queue_go_stale_six_hours_after_the_last_change_and_never_in_a_song() {
        let mut party = an_evening();
        party.touch(at(0));
        assert!(!party.is_over(at(5 * 60 + 59)), "prepared in the afternoon");
        assert!(party.is_over(at(6 * 60)));
        party.stage_is(PlaybackState::Playing);
        party.touch(at(0));
        assert!(!party.is_over(at(24 * 60)));
        party.stage_is(PlaybackState::Score);
        assert!(!party.is_over(Utc::now()), "a song counts as a change");
        party.touch(at(0));
        party.begin_loading(&song("5")).unwrap();
        assert!(!party.is_over(at(24 * 60)));

        let mut empty = Party::default();
        empty.touch(at(0));
        assert!(!empty.is_over(at(24 * 60)), "nothing is left to empty");
    }

    #[test]
    fn a_file_without_a_time_is_as_old_as_the_last_evening() {
        let mut document = serde_json::to_value(an_evening().to_save()).unwrap();
        document.as_object_mut().unwrap().remove("changedAt");
        let open = |last| {
            let document = serde_json::from_value(document.clone()).unwrap();
            let mut party = Party::restore(document, PlayersDocument::first_start().players, find);
            party.changed_before(last, at(0));
            party
        };
        assert!(open(Some(at(-3 * 24 * 60))).is_over(at(0)));
        assert!(!open(Some(at(-5 * 60))).is_over(at(0)));
        assert!(!open(None).is_over(at(0)), "nobody ever sang: these are for the first evening");
        let mut party = open(None);
        party.touch(at(-60));
        party.changed_before(Some(at(-3 * 24 * 60)), at(0));
        assert!(!party.is_over(at(0)), "the file's own time counts first");
    }

    #[test]
    fn a_removed_singer_leaves_the_queue_and_only_their_own_songs_go() {
        let mut party = an_evening();
        remove(&mut party, "ola");
        let state = look(&mut party);
        assert_eq!(ids(&party), ["2", "3"], "the song nobody was named for stays");
        assert_eq!(party.queue[0].named, [named("Ben")]);
        assert_eq!(state.evening, ["Ben"]);
        assert!(state.floor.mics.iter().all(|mic| mic.holder.is_none()));
    }

    #[test]
    fn a_song_on_the_stage_goes_with_its_only_singer_but_not_while_it_is_sung() {
        let mut party = an_evening();
        let first = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Queue(first)));
        party.stage_is(PlaybackState::Loaded);
        remove(&mut party, "Ola");
        assert!(party.discard_stale_preload());

        let mut party = an_evening();
        let first = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Queue(first)));
        party.stage_is(PlaybackState::Playing);
        remove(&mut party, "Ola");
        assert!(!party.discard_stale_preload());
        assert_eq!(party.lane_names(), [(2, Some("Ola".into()))], "she sings it to the end");
        party.stage_is(PlaybackState::Score);
        assert!(!party.discard_stale_preload(), "the result stays");
        assert!(look(&mut party).floor.mics.iter().all(|mic| mic.holder.is_none()));
    }

    #[test]
    fn a_claimed_name_keeps_its_microphone_and_its_songs() {
        let mut party = an_evening();
        let before = look(&mut party);
        let claim = |from_phone| SingerChange::Claim { client_id: "new phone".into(), name: "Ola".into(), from_phone };
        assert_eq!(party.change_singers(claim(false)), Err(SingerRefused::HasPhone));
        party.change_singers(claim(true)).unwrap();
        let after = look(&mut party);
        assert_eq!((before.queue, before.floor.mics), (after.queue, after.floor.mics));
        assert_eq!(party.evening.of_phone_own("new phone").unwrap().name, "Ola");
        assert!(party.evening.of_phone_own("phone of Ola").is_none());
    }

    /// Eight slots, each with a microphone.
    #[test]
    fn a_phone_is_its_owners_until_they_take_another_microphone() {
        let mut party = an_evening();
        let seats = vec![(5, "phone of Ola".to_owned())];
        // The place comes before the floor knows of it: its owner is given it once it does
        assert_eq!(party.set_phones(&seats), []);
        assert!(!party.phones_differ(&seats));
        let mut players = party.players.clone();
        players.push(PlayerConfig::new(5));
        players.last_mut().unwrap().mic = Some(MicBinding { device_id: "phone:x".into(), channel: MicChannelSide::Mono });
        players.last_mut().unwrap().active = true;
        party.set_players(players);
        assert!(party.phones_differ(&seats));
        assert_eq!(party.set_phones(&seats), []);
        let holder = |party: &Party, mic: i32| {
            party.microphones().now.iter().find(|now| now.mic == mic).and_then(|now| now.holder.clone())
        };
        assert_eq!(holder(&party, 5), Some(Holder::Name("Ola".into())));
        assert!(!party.phones_differ(&seats));
        assert_eq!(party.microphones().phones[0].of.as_deref(), Some("Ola"));

        // Somebody else sings into it: it stays a phone
        party.mic_command(MicCommand::Pass { mic: 5, to: Holder::Name("Ben".into()) }).unwrap();
        assert_eq!(party.set_phones(&seats), []);
        // It comes back to her, and she takes a real one: it is none any more
        party.mic_command(MicCommand::Pass { mic: 5, to: Holder::Name("Ola".into()) }).unwrap();
        party.mic_command(MicCommand::Take { mic: 1, who: Holder::Name("Ola".into()) }).unwrap();
        assert!(party.phones_differ(&seats));
        assert_eq!(party.set_phones(&seats), seats);

        // After an evening's end it is theirs again once they are back
        party.end_evening();
        party.set_phones(&seats);
        assert_eq!(holder(&party, 5), None);
        join(&mut party, "Ola");
        assert!(party.phones_differ(&seats));
        party.set_phones(&seats);
        assert_eq!(holder(&party, 5), Some(Holder::Name("Ola".into())));
    }

    #[test]
    fn the_tv_is_told_whose_phone_is_in_the_warning_and_for_three_minutes_at_most() {
        let mut party = Party::default();
        join(&mut party, "Ola");
        party.set_phone_warning("phone of Ola", Some(("iphone", "192.168.1.20")));
        party.set_phone_warning("a stranger's", Some(("android", "10.0.0.2")));
        let told = |party: &Party| party.phone_help().into_iter().map(|help| (help.name, help.browser, help.address)).collect::<Vec<_>>();
        let other = (None, "android".into(), "10.0.0.2".into());
        assert_eq!(told(&party), [(Some("Ola".into()), "iphone".into(), "192.168.1.20".into()), other.clone()]);
        party.set_phone_warning("phone of Ola", None);
        assert_eq!(told(&party), [other]);
        assert!(!party.drop_old_warnings(Instant::now()));
        assert!(party.drop_old_warnings(Instant::now() + STUCK_FOR));
        assert!(told(&party).is_empty());
    }

    fn party_of_eight() -> Party {
        let mut party = Party::restore(PartyDocument::default(), (1..=8).map(PlayerConfig::new).collect(), find);
        let mut players = party.players.clone();
        for player in &mut players {
            player.active = true;
        }
        party.set_players(players);
        give_microphones(&mut party);
        party
    }

    #[test]
    fn eight_named_singers_sing_the_song_they_were_queued_for() {
        let mut party = party_of_eight();
        let names: Vec<String> = (1..=9).map(|id| format!("Singer {id}")).collect();
        names.iter().for_each(|name| join(&mut party, name));
        let singers = |count: usize| names[..count].iter().map(|name| named(name)).collect::<Vec<_>>();
        assert_eq!(add(&mut party, "1", singers(9), false), Err(QueueRefused::Singers), "no more than eight");
        let in_turn = |(at, singer)| NextSinger { voice: Some(at % 2), ..singer };
        add(&mut party, "duet", singers(8).into_iter().enumerate().map(in_turn).collect(), false).unwrap();

        let id = party.queue[0].id;
        assert!(load(&mut party, LoadFrom::Queue(id)));
        party.stage_is(PlaybackState::Loaded);
        assert_eq!(who(&party.placed()), (1..=8).map(|id| (id, (id - 1) % 2)).collect::<Vec<_>>());
        (1..=8).for_each(|mic| {
            party.hear(&held(mic));
        });
        assert!(look(&mut party).floor.may_start);
        let sung: Vec<_> = (1..).zip(&names[..8]).map(|(id, name)| (id, Some(name.clone()))).collect();
        assert_eq!(party.lane_names(), sung);
        party.stage_is(PlaybackState::Playing);
        party.stage_is(PlaybackState::Score);

        // A restart keeps what each of them holds.
        let mut again = Party::restore(party.to_save(), party.players.clone(), find);
        let holders = |party: &mut Party| look(party).floor.mics.into_iter().map(|mic| mic.holder).collect::<Vec<_>>();
        assert_eq!(holders(&mut again), holders(&mut party));
        assert_eq!(holders(&mut again)[7], Some(FloorWho::Name("Singer 8".into())));
    }

    #[test]
    fn a_queue_for_a_microphone_that_was_removed_still_loads() {
        let mut party = party_of_eight();
        party.enqueue(song("1"), Some(vec![2, 7]));
        party.enqueue(song("2"), Some(vec![7]));
        let four = party.players[..4].to_vec();
        assert_eq!((party.most_singers(), Party::restore(PartyDocument::default(), four.clone(), find).most_singers()), (8, 4));
        let mut again = Party::restore(party.to_save(), four, find);
        let state = look(&mut again);
        assert_eq!(state.floor.mics.len(), 4);
        assert_eq!(who(&state.queue[0].singers), [(2, 0)]);
        assert_eq!(who(&state.queue[1].singers), [(1, 0), (2, 0), (3, 0), (4, 0)], "everyone instead");
    }
}
