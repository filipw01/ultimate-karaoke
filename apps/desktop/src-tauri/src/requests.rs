//! The guests' requests as the DJ has them, over the rules of `uk-core`. The half of `uk-songbook`'s `RequestDesk` the
//! DJ's side needs, with the same names: that one takes its place when the songbook is wired in.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use uk_core::queue::{RestoredParty, SavedRequest};
use uk_core::songbook::{GuestRequests, NewRequest, QueueView, Refusal};

/// A request the DJ has to decide.
#[derive(Debug, Clone, PartialEq)]
pub struct DeskRequest {
    pub id: String,
    pub song_id: String,
    pub guest: String,
    pub at: DateTime<Utc>,
    /// Kept over a restart: no phone follows it any more.
    pub from_before: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Requester {
    pub guest: String,
    pub from_before: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RequestDesk {
    book: GuestRequests,
    before: Vec<DeskRequest>,
    /// Who asked, before a restart, for songs in the queue or on stage. By song id.
    carried: HashMap<String, String>,
    taken_down: usize,
}

impl RequestDesk {
    pub fn restore(party: &RestoredParty) -> Self {
        let carried = party.queue.iter().filter_map(|(song, guest)| Some((song.id.clone(), guest.clone()?))).collect();
        let before = party.requests.iter().enumerate().map(|(i, (song, request))| DeskRequest {
            id: format!("before-{i}"),
            song_id: song.id.clone(),
            guest: request.guest.clone(),
            at: request.at,
            from_before: true,
        });
        Self { before: before.collect(), carried, ..Self::default() }
    }

    pub fn to_save(&self) -> Vec<SavedRequest> {
        self.waiting().into_iter().map(|r| SavedRequest { song_id: r.song_id, guest: r.guest, at: r.at }).collect()
    }

    pub fn request(&mut self, new: NewRequest, now: DateTime<Utc>, view: QueueView) -> Result<(), Refusal> {
        if let Some(before) = self.before.iter().find(|r| r.song_id == new.song_id) {
            return Err(Refusal::RequestedBy(before.guest.clone()));
        }

        self.taken_down += 1;
        self.book.add(self.taken_down.to_string(), new, now, view).map(drop)
    }

    /// The DJ takes it: returns the song. None: there is no such request any more.
    pub fn accept(&mut self, id: &str) -> Option<String> {
        if let Some(at) = self.before.iter().position(|r| r.id == id) {
            let DeskRequest { song_id, guest, .. } = self.before.remove(at);
            self.carried.insert(song_id.clone(), guest);
            return Some(song_id);
        }

        self.book.accept(id).map(|r| r.song_id.clone())
    }

    pub fn dismiss(&mut self, id: &str) {
        self.before.retain(|r| r.id != id);
        self.book.dismiss(id);
    }

    /// After every change of the queue or of the song on stage.
    pub fn observe(&mut self, view: QueueView) {
        self.book.observe(view.loaded_song_id);
        self.carried.retain(|id, _| view.loaded_song_id == Some(id) || view.queue.contains(&id.as_str()));
    }

    /// This session's requests in their order, then the ones from before.
    pub fn waiting(&self) -> Vec<DeskRequest> {
        let new = self.book.waiting().map(|r| DeskRequest {
            id: r.id.clone(),
            song_id: r.song_id.clone(),
            guest: r.guest.clone(),
            at: r.at,
            from_before: false,
        });
        new.chain(self.before.iter().cloned()).collect()
    }

    /// Who asked for a song in the queue or on stage, so the DJ can call them up.
    pub fn requester_of(&self, song_id: &str, view: QueueView) -> Option<Requester> {
        let new = self.book.requester_of(song_id, view).map(|guest| Requester { guest: guest.into(), from_before: false });
        new.or_else(|| self.carried.get(song_id).map(|guest| Requester { guest: guest.clone(), from_before: true }))
    }
}
