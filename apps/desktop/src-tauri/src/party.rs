//! The evening's bookkeeping: the players, the queue and who sings what, the guests' requests, and the song on stage.
//! Pure: what the library knows about the songs comes in from outside, and [`crate::stage`] does what takes time. The players
//! are those of `uk-app`'s desk and what the stage does is its own: both are told here after every change.
//!
//! `uk-core`'s `Playlist` knows its entries by their song only. Here an entry has an id of its own (a song may be queued
//! twice) and its singers; the rules (who sings which voice, requests, playback) are `uk-core`'s.

use std::collections::HashMap;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;
use uk_app::songbook::{PartyView, QueueRow};
use uk_core::displays::DisplayId;
use uk_core::game::duet_voices::{DuetChoice, singers};
use uk_core::localization::text;
use uk_core::playback::PlaybackState;
use uk_core::players::PlayerConfig;
use uk_core::queue::{SavedParty, SavedQueueEntry, SavedRequest};
use uk_core::songbook::{NewRequest, QueueView};
use uk_core::songs::Song;
use uk_songbook::{DeskRequest, RequestDesk};
use uk_store::documents::Document;

use crate::mirrors;

// --- What is kept ---

/// `party.json` in Ultrastar DJ's format. It ignores the fields that are new here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartyDocument {
    queue: Vec<SavedEntry>,
    requests: Vec<SavedRequest>,
    new_songs_for: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct SavedEntry {
    #[serde(flatten)]
    entry: SavedQueueEntry,
    #[serde(flatten)]
    who: Who,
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
    /// The DJ's choice for a duet. None: the first two take a voice each.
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
    pub id: i32,
    pub color: String,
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

/// A song in the queue, requested or on stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PartySong {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub is_duet: bool,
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

/// What the queue's side needs of the stage. The rest is in [`crate::player::PlayerCard`].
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
}

// --- The party ---

struct Entry {
    id: u32,
    song: Song,
    who: Who,
}

struct OnStage {
    /// With its notes.
    song: Song,
    who: Who,
    /// Who sang which voice when the DJ last said yes to it. Only a duet needs one.
    agreed: Option<Vec<Singer>>,
}

#[derive(Default)]
struct Stage {
    state: PlaybackState,
    on: Option<OnStage>,
    loading: Option<(u32, Loading)>,
}

/// A singer of the song on stage, for the stage and the player card.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub singer: Singer,
    pub display: DisplayId,
}

#[derive(Default)]
pub struct Party {
    players: Vec<PlayerConfig>,
    new_songs_for: Vec<i32>,
    queue: Vec<Entry>,
    desk: RequestDesk,
    stage: Stage,
    /// Who is on which open display.
    displays: Vec<(DisplayId, Vec<i32>)>,
    /// Numbers entries and loads.
    last_id: u32,
    revision: u32,
}

/// Where a song for the stage comes from.
#[derive(Debug, Clone, PartialEq, Deserialize, Type)]
pub enum LoadFrom {
    Library(String),
    /// Leaves the queue once it is loaded.
    Queue(u32),
    /// Is accepted once it is loaded.
    Request(String),
}

/// Why something was not done, for the DJ.
pub type Refused = String;

pub fn gone() -> Refused {
    text::get("guest.gone", "This song is no longer available")
}

impl Party {
    /// Songs that are no longer in the library are left out.
    pub fn restore(document: PartyDocument, players: Vec<PlayerConfig>, find: impl Fn(&str) -> Option<Song>) -> Self {
        let queue = document.queue.iter().map(|saved| saved.entry.clone()).collect();
        let (desk, songs) = RequestDesk::restore(&SavedParty { queue, requests: document.requests }, &find);
        let mut party = Self { players, new_songs_for: document.new_songs_for, desk, ..Self::default() };
        // What was left out there is missing in the same places here
        let who = document.queue.into_iter().filter(|saved| find(&saved.entry.song_id).is_some()).map(|saved| saved.who);
        for (song, who) in songs.into_iter().zip(who) {
            party.add(song, who);
        }
        party
    }

    pub fn to_save(&self) -> PartyDocument {
        let queue = self.queue.iter().map(|entry| SavedEntry {
            entry: SavedQueueEntry { song_id: entry.song.id.clone(), guest: self.guest_of(&entry.song.id).map(|g| g.name) },
            who: entry.who.clone(),
        });
        PartyDocument {
            queue: queue.collect(),
            requests: self.view(|view| view.desk.to_save(QueueView::default())).requests,
            new_songs_for: self.new_songs_for.clone(),
        }
    }

    // --- Players ---

    /// As the desk has them now.
    pub fn set_players(&mut self, players: Vec<PlayerConfig>) {
        self.players = players;
    }

    pub fn set_displays(&mut self, displays: Vec<(DisplayId, Vec<i32>)>) {
        self.displays = displays;
    }

    /// Who is there to sing. On the stage they also need a microphone and a display: [`placed`](Self::placed).
    fn available(&self) -> Vec<i32> {
        self.players.iter().filter(|player| player.active).map(|player| player.id).collect()
    }

    /// Whether the desk may be told so.
    pub fn may_set_active(&self, player_id: i32, active: bool) -> Result<(), Refused> {
        if !active && self.available() == [player_id] {
            return Err(text::get("window.pick_least_one_singer", "Pick at least one singer"));
        }
        Ok(())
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

    fn add(&mut self, song: Song, who: Who) {
        let id = self.next_id();
        self.queue.push(Entry { id, song, who: who.tidy() });
    }

    /// At the end. `players`: None: whoever new songs are for.
    pub fn enqueue(&mut self, song: Song, players: Option<Vec<i32>>) {
        let who = players.map_or_else(|| Who::just(&self.new_songs_for), |players| Who::just(&players));
        self.add(song, who);
    }

    fn at(&self, entry_id: u32) -> Option<usize> {
        self.queue.iter().position(|entry| entry.id == entry_id)
    }

    pub fn remove(&mut self, entry_id: u32) {
        self.queue.retain(|entry| entry.id != entry_id);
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
        let running = self.stage.state.can_stop();
        let target = match entry_id {
            Some(id) => self.queue.iter_mut().find(|entry| entry.id == id).map(|entry| &mut entry.who),
            None => self.stage.on.as_mut().filter(|_| !running).map(|on| &mut on.who),
        };
        *target.ok_or_else(gone)? = who.tidy();
        if entry_id.is_none() {
            self.agree();
        }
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
            LoadFrom::Queue(id) => {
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

    /// The stage told its state.
    pub fn stage_is(&mut self, state: PlaybackState) {
        self.stage.state = state;
    }

    /// The old song leaves the stage. The ticket is for [`loaded`](Self::loaded): a later load makes it worthless.
    pub fn begin_loading(&mut self, song: &Song) -> Result<u32, Refused> {
        if self.is_singing() {
            return Err(text::get("game_player.load_blocked", "A song is playing — stop it (⏹) to load another one"));
        }
        self.stage.on = None;
        let ticket = self.next_id();
        self.stage.loading = Some((ticket, Loading { title: song.title.clone(), artist: song.artist.clone() }));
        Ok(ticket)
    }

    /// The DJ has changed their mind, or it failed. False: that one no longer loads.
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
        self.stage.on = Some(OnStage { song, who, agreed: None });
        if was_chosen {
            self.agree();
        }
        match from {
            LoadFrom::Library(_) => {}
            LoadFrom::Queue(id) => self.remove(*id),
            LoadFrom::Request(id) => drop(self.desk.accept(id)),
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

    /// Who would sing the song on stage; without one, the songs that are queued from now on.
    pub fn next_singers(&self) -> Vec<Singer> {
        if self.stage.on.is_some() { self.singers_on_stage() } else { self.singers_of(&Who::just(&self.new_songs_for), 1) }
    }

    pub fn set_next_singers(&mut self, players: Vec<i32>) -> Result<(), Refused> {
        if self.stage.on.is_some() {
            return self.set_who(None, Who::just(&players));
        }
        self.set_new_songs_for(players);
        Ok(())
    }

    /// Who really sings: with a microphone and on an open display.
    pub fn placed(&self) -> Vec<Placed> {
        let Some(on) = &self.stage.on else { return Vec::new() };
        let display = |id: i32| self.displays.iter().find(|(_, players)| players.contains(&id)).map(|(display, _)| *display);
        let has_mic = |id: i32| self.players.iter().any(|player| player.id == id && player.mic.is_some());
        let available = self.available().into_iter().filter(|id| has_mic(*id) && display(*id).is_some()).collect();
        let singers = Self::singers_among(available, &on.who, self.voices_on_stage());
        singers.into_iter().filter_map(|singer| Some(Placed { display: display(singer.player_id)?, singer })).collect()
    }

    /// The DJ has seen who sings which voice of the duet on stage.
    pub fn agree(&mut self) {
        let singers = self.placed().into_iter().map(|placed| placed.singer).collect();
        if let Some(on) = &mut self.stage.on {
            on.agreed = Some(singers);
        }
    }

    /// None: not a duet. True: nobody said yes to these singers yet, so the DJ is asked before the song starts.
    pub fn is_duet_open(&self) -> Option<bool> {
        let on = self.stage.on.as_ref().filter(|_| self.voices_on_stage() > 1)?;
        let placed = self.placed();
        Some(!placed.is_empty() && on.agreed.as_ref().is_none_or(|agreed| !agreed.iter().eq(placed.iter().map(|p| &p.singer))))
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
        self.with_view(|desk, view| desk.observe(view));
        let look = |song: &Song| {
            let known = songs.get(&song.id);
            let shown = known.map_or(song, |(now, _)| now);
            PartySong {
                id: shown.id.clone(),
                title: shown.title.clone(),
                artist: shown.artist.clone(),
                is_duet: shown.is_duet,
                unavailable: known.map_or_else(|| Some(gone()), |(_, why)| why.clone()),
            }
        };
        let queue = self.queue.iter().map(|entry| {
            let song = look(&entry.song);
            let singers = self.singers_of(&entry.who, if song.is_duet { 2 } else { 1 });
            QueueEntry { id: entry.id, guest: self.guest_of(&song.id), song, who: entry.who.clone(), singers }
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
            players: self.players.iter().map(|p| Player { id: p.id, color: p.color.clone(), active: p.active }).collect(),
            new_songs_for: self.new_songs_for.clone(),
            queue: queue.collect(),
            requests: self.desk.waiting().into_iter().map(request).collect(),
            stage,
        }
    }
}

#[cfg(test)]
mod tests {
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
        party.may_set_active(id, active).unwrap();
        party.players.iter_mut().find(|player| player.id == id).unwrap().active = active;
    }

    /// Everyone has a microphone, and the players of display 1 and 2 are these.
    fn on_displays(party: &mut Party, first: &[i32], second: &[i32]) {
        for player in &mut party.players {
            player.mic = Some(MicBinding::new(format!("mic {}", player.id), MicChannelSide::Mono));
        }
        party.set_displays(vec![(DisplayId::Beamer1, first.into()), (DisplayId::Beamer2, second.into())]);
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
        assert!(party.may_set_active(2, false).is_err(), "somebody has to sing");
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
    fn who_sings_has_a_microphone_and_a_display() {
        let mut party = party();
        let placed =
            |party: &Party| -> Vec<(i32, DisplayId)> { party.placed().iter().map(|p| (p.singer.player_id, p.display)).collect() };
        assert!(load(&mut party, LoadFrom::Library("1".into())));
        assert_eq!(placed(&party), [], "no microphones yet");
        on_displays(&mut party, &[2], &[1, 3]);
        assert_eq!(placed(&party), [(1, DisplayId::Beamer2), (2, DisplayId::Beamer1)], "player 3 is not set up");
        party.players[0].mic = None;
        assert_eq!(placed(&party), [(2, DisplayId::Beamer1)]);
        party.set_displays(Vec::new());
        assert_eq!(placed(&party), []);
    }

    #[test]
    fn a_duet_asks_again_when_its_singers_change() {
        let mut party = party();
        on_displays(&mut party, &[1, 2, 3], &[]);
        assert!(load(&mut party, LoadFrom::Library("1".into())));
        assert_eq!(party.is_duet_open(), None);
        assert!(load(&mut party, LoadFrom::Library("duet".into())));
        assert_eq!(party.is_duet_open(), Some(true), "nobody chose the voices");
        party.agree();
        assert_eq!(party.is_duet_open(), Some(false));
        party.players[1].mic = None;
        assert_eq!(party.is_duet_open(), Some(true), "player 2 lost their microphone");

        // Chosen in the queue already
        party.players[1].mic = party.players[0].mic.clone();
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
        // And Ultrastar DJ reads it as its own
        let theirs = <SavedParty as Document>::load(&store);
        assert_eq!((theirs.queue.len(), theirs.queue[3].guest.as_deref()), (4, Some("Guest")));
    }
}
