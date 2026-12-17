//! The evening's bookkeeping: the players, the queue and who sings what, the guests' requests, and the song on stage.
//! Pure: what the library knows about the songs comes in from outside, and [`crate::stage`] does what takes time.
//!
//! `uk-core`'s `Playlist` knows its entries by their song only. Here an entry has an id of its own (a song may be queued
//! twice) and its singers; the rules (who sings which voice, requests, playback) are `uk-core`'s.

use std::collections::HashMap;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;
use uk_core::game::duet_voices::{DuetChoice, singers};
use uk_core::localization::text;
use uk_core::playback::{PlaybackEvent, PlaybackState};
use uk_core::players::PlayerConfig;
use uk_core::queue::{SavedParty, SavedQueueEntry, SavedRequest};
use uk_core::songbook::{NewRequest, QueueView};
use uk_core::songs::Song;
use uk_store::documents::Document;

use crate::mirrors::{self, LyricsHiding, PlayButton};
use crate::requests::RequestDesk;

/// No display is built yet, so none can be missing: as in Ultrastar DJ's single-screen mode, where it opens with the song.
const ANY_DISPLAY_OPEN: bool = true;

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StageView {
    pub state: mirrors::PlaybackState,
    pub song: Option<PartySong>,
    /// The title of the song that is loading.
    pub loading: Option<String>,
    pub guest: Option<Guest>,
    pub who: Who,
    pub singers: Vec<Singer>,
    pub lyrics_hiding: LyricsHiding,
    pub speed_round: bool,
    pub can_load: bool,
    pub play_button: PlayButton,
    pub can_play: bool,
    pub can_stop: bool,
    pub can_home: bool,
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
}

#[derive(Default)]
struct Stage {
    state: PlaybackState,
    on: Option<OnStage>,
    loading: Option<Loading>,
    lyrics_hiding: LyricsHiding,
    speed_round: bool,
    /// From Play on, whoever sings is fixed.
    singing: Option<Vec<Singer>>,
}

struct Loading {
    ticket: u32,
    title: String,
}

#[derive(Default)]
pub struct Party {
    players: Vec<PlayerConfig>,
    new_songs_for: Vec<i32>,
    queue: Vec<Entry>,
    desk: RequestDesk,
    stage: Stage,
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

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Type)]
pub enum Transport {
    Play,
    Pause,
    Resume,
    Stop,
    Home,
}

/// Why something was not done, for the DJ.
pub type Refused = String;

fn gone() -> Refused {
    text::get("guest.gone", "This song is no longer available")
}

impl Party {
    /// Songs that are no longer in the library are left out.
    pub fn restore(document: PartyDocument, players: Vec<PlayerConfig>, find: impl Fn(&str) -> Option<Song>) -> Self {
        let queue = document.queue.iter().map(|saved| saved.entry.clone()).collect();
        let restored = SavedParty { queue, requests: document.requests }.restore(&find);
        let desk = RequestDesk::restore(&restored);
        let mut party = Self { players, new_songs_for: document.new_songs_for, desk, ..Self::default() };
        // What was left out there is missing in the same places here
        let who = document.queue.into_iter().filter(|saved| find(&saved.entry.song_id).is_some()).map(|saved| saved.who);
        for ((song, _), who) in restored.queue.into_iter().zip(who) {
            party.add(song, who);
        }
        party
    }

    pub fn to_save(&self) -> PartyDocument {
        let queue = self.queue.iter().map(|entry| SavedEntry {
            entry: SavedQueueEntry { song_id: entry.song.id.clone(), guest: self.guest_of(&entry.song.id).map(|g| g.name) },
            who: entry.who.clone(),
        });
        PartyDocument { queue: queue.collect(), requests: self.desk.to_save(), new_songs_for: self.new_songs_for.clone() }
    }

    // --- Players ---

    pub fn players(&self) -> &[PlayerConfig] {
        &self.players
    }

    /// Who can sing now. With microphones and displays it will also need one of each.
    fn available(&self) -> Vec<i32> {
        self.players.iter().filter(|player| player.active).map(|player| player.id).collect()
    }

    pub fn set_active(&mut self, player_id: i32, active: bool) -> Result<(), Refused> {
        if !active && self.available() == [player_id] {
            return Err(text::get("window.pick_least_one_singer", "Pick at least one singer"));
        }
        self.players.iter_mut().filter(|player| player.id == player_id).for_each(|player| player.active = active);
        Ok(())
    }

    pub fn set_new_songs_for(&mut self, players: Vec<i32>) {
        self.new_songs_for = Who { players, voices: None }.tidy().players;
    }

    fn singers_of(&self, who: &Who, voices: usize) -> Vec<Singer> {
        let available = self.available();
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
        Ok(())
    }

    // --- Requests ---

    fn with_view<T>(&mut self, ask: impl FnOnce(&mut RequestDesk, QueueView) -> T) -> T {
        let queue: Vec<&str> = self.queue.iter().map(|entry| entry.song.id.as_str()).collect();
        let loaded_song_id = self.stage.on.as_ref().map(|on| on.song.id.as_str());
        ask(&mut self.desk, QueueView { queue: &queue, active_index: None, loaded_song_id })
    }

    fn guest_of(&self, song_id: &str) -> Option<Guest> {
        let queue: Vec<&str> = self.queue.iter().map(|entry| entry.song.id.as_str()).collect();
        let loaded_song_id = self.stage.on.as_ref().map(|on| on.song.id.as_str());
        let view = QueueView { queue: &queue, active_index: None, loaded_song_id };
        self.desk.requester_of(song_id, view).map(|r| Guest { name: r.guest, from_before: r.from_before })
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

    /// Takes the old song off the stage. The ticket is for [`loaded`](Self::loaded): a later load makes it worthless.
    pub fn begin_loading(&mut self, song: &Song) -> Result<u32, Refused> {
        if !self.step(PlaybackEvent::SongUnloaded) {
            return Err(text::get("game_player.load_blocked", "A song is playing — stop it (⏹) to load another one"));
        }
        self.stage.on = None;
        let ticket = self.next_id();
        self.stage.loading = Some(Loading { ticket, title: song.title.clone() });
        Ok(ticket)
    }

    /// The DJ has changed their mind, or it failed. False: that one no longer loads.
    pub fn end_loading(&mut self, ticket: u32) -> bool {
        let is_this = self.stage.loading.as_ref().is_some_and(|loading| loading.ticket == ticket);
        if is_this {
            self.stage.loading = None;
        }
        is_this
    }

    pub fn cancel_loading(&mut self) {
        self.stage.loading = None;
    }

    /// False: another song was chosen meanwhile, or none.
    pub fn loaded(&mut self, ticket: u32, song: Song, who: Who, from: &LoadFrom) -> bool {
        if !self.end_loading(ticket) || !self.step(PlaybackEvent::SongLoaded) {
            return false;
        }
        self.stage.on = Some(OnStage { song, who });
        match from {
            LoadFrom::Library(_) => {}
            LoadFrom::Queue(id) => self.remove(*id),
            LoadFrom::Request(id) => drop(self.desk.accept(id)),
        }
        true
    }

    fn step(&mut self, event: PlaybackEvent) -> bool {
        let next = self.stage.state.after(event, ANY_DISPLAY_OPEN);
        self.stage.state = next.unwrap_or(self.stage.state);
        next.is_some()
    }

    /// Nothing is heard or shown yet: the countdown is over at once, and the song lasts until Stop.
    pub fn transport(&mut self, action: Transport) {
        match action {
            Transport::Play => {
                if self.stage.on.is_some() && self.step(PlaybackEvent::Play) {
                    self.stage.singing = Some(self.singers_on_stage());
                    self.step(PlaybackEvent::CountdownDone);
                }
            }
            Transport::Pause => drop(self.step(PlaybackEvent::Pause)),
            Transport::Resume => drop(self.step(PlaybackEvent::Resume)),
            Transport::Stop => {
                if self.step(PlaybackEvent::Stop) {
                    self.stage.singing = None;
                }
            }
            Transport::Home => drop(self.step(PlaybackEvent::Home)),
        }
    }

    pub fn set_lyrics_hiding(&mut self, hiding: LyricsHiding) {
        self.stage.lyrics_hiding = hiding;
    }

    pub fn set_speed_round(&mut self, on: bool) {
        self.stage.speed_round = on;
    }

    /// Somebody sings, or is about to.
    pub fn is_singing(&self) -> bool {
        self.stage.state.can_stop()
    }

    fn singers_on_stage(&self) -> Vec<Singer> {
        let Some(on) = &self.stage.on else { return Vec::new() };
        let voices = on.song.notes.as_ref().map_or(1, Vec::len);
        self.stage.singing.clone().unwrap_or_else(|| self.singers_of(&on.who, voices))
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
        let request = |request: crate::requests::DeskRequest| {
            let unknown = Song { id: request.song_id.clone(), title: request.song_id, ..Song::default() };
            let guest = Guest { name: request.guest, from_before: request.from_before };
            GuestRequest { id: request.id, song: look(&unknown), guest }
        };
        let Stage { state, on, loading, .. } = &self.stage;
        let song = on.as_ref().map(|on| {
            // What it turned out to be, not what its title promised
            PartySong { is_duet: on.song.notes.as_ref().is_some_and(|voices| voices.len() > 1), ..look(&on.song) }
        });
        let stage = StageView {
            state: (*state).into(),
            guest: song.as_ref().and_then(|song| self.guest_of(&song.id)),
            loading: loading.as_ref().map(|loading| loading.title.clone()),
            who: on.as_ref().map(|on| on.who.clone()).unwrap_or_default(),
            singers: self.singers_on_stage(),
            lyrics_hiding: self.stage.lyrics_hiding,
            speed_round: self.stage.speed_round,
            can_load: !state.can_stop(),
            play_button: state.play_button().into(),
            can_play: song.is_some() && state.play_button_enabled(ANY_DISPLAY_OPEN),
            can_stop: state.can_stop(),
            can_home: state.can_home(),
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
        party.set_active(3, true).unwrap();
        party.enqueue(song("1"), Some(vec![3]));
        party.enqueue(song("2"), Some(vec![2, 3]));
        party.set_active(3, false).unwrap();
        let state = look(&mut party);
        assert_eq!(who(&state.queue[0].singers), [(1, 0), (2, 0)]);
        assert_eq!(who(&state.queue[1].singers), [(2, 0)]);
        // Back again, so is the choice
        party.set_active(3, true).unwrap();
        assert_eq!(who(&look(&mut party).queue[0].singers), [(3, 0)]);

        party.set_active(3, false).unwrap();
        party.set_active(1, false).unwrap();
        assert!(party.set_active(2, false).is_err(), "somebody has to sing");
    }

    #[test]
    fn the_voices_of_a_duet() {
        let mut party = party();
        party.set_active(3, true).unwrap();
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
        let stage = look(&mut party).stage;
        assert_eq!((stage.state, who(&stage.singers)), (mirrors::PlaybackState::Loaded, vec![(2, 0)]));
        assert!(stage.can_play && !stage.can_stop);

        party.transport(Transport::Play);
        assert!(party.is_singing());
        let second = party.queue[0].id;
        assert!(party.begin_loading(&song("2")).is_err(), "nothing pushes a singer off the stage");
        assert!(party.set_who(None, Who::default()).is_err());
        party.set_active(2, false).unwrap();
        let stage = look(&mut party).stage;
        assert_eq!((who(&stage.singers), stage.play_button, stage.can_load), (vec![(2, 0)], PlayButton::Pause, false));

        party.transport(Transport::Stop);
        assert_eq!(look(&mut party).stage.state, mirrors::PlaybackState::Score);
        assert!(load(&mut party, LoadFrom::Queue(second)));
        assert_eq!(who(&look(&mut party).stage.singers), [(1, 0)]);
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
        assert_eq!((stage.song, stage.loading, stage.can_play), (None, None, false));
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
