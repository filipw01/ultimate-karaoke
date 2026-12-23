use std::collections::HashMap;

use chrono::{DateTime, Utc};
use uk_core::queue::{SavedParty, SavedQueueEntry, SavedRequest};
use uk_core::songbook::{GuestRequestStatus, GuestRequests, NewRequest, QueueView, Refusal};
use uk_core::songs::Song;

use crate::MyRequest;

/// The guests' requests as both sides see them: the host's list, the names in the queue, "my requests" on each phone, and
/// what survives a restart ([`SavedParty`]). Requests from before a restart are no longer tied to a phone: the host still
/// has them, and nobody else can ask for the same song, but no phone lists or cancels them.
///
/// The app owns it together with the queue, and after every change of the queue or the loaded song calls
/// [`observe`](Self::observe) and stores [`to_save`](Self::to_save).
#[derive(Debug, Clone, Default)]
pub struct RequestDesk {
    book: GuestRequests,
    before: Vec<DeskRequest>,
    /// Who asked for songs in the queue or on stage, before a restart. By song id.
    carried: HashMap<String, String>,
    /// Requests of this session so far, which numbers them.
    taken_down: usize,
}

/// A request the host has to decide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskRequest {
    pub id: String,
    pub song_id: String,
    pub guest: String,
    pub at: DateTime<Utc>,
    /// Kept over a restart.
    pub from_before: bool,
}

/// Who asked for a song in the queue or on stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requester<'a> {
    pub guest: &'a str,
    pub from_before: bool,
}

impl RequestDesk {
    /// Takes over what the last run saved. Returns the songs for the queue; songs no longer in the library are left out.
    pub fn restore(saved: &SavedParty, find: impl Fn(&str) -> Option<Song>) -> (Self, Vec<Song>) {
        let party = saved.restore(find);
        let carried = party.queue.iter().filter_map(|(song, guest)| Some((song.id.clone(), guest.clone()?))).collect();
        let before = party.requests.into_iter().enumerate().map(|(i, (song, request))| DeskRequest {
            id: format!("before-{i}"),
            song_id: song.id,
            guest: request.guest,
            at: request.at,
            from_before: true,
        });
        let desk = Self { before: before.collect(), carried, ..Self::default() };
        (desk, party.queue.into_iter().map(|(song, _)| song).collect())
    }

    /// What to keep for the next start: the queue with who asked for what, and the requests not decided yet.
    pub fn to_save(&self, view: QueueView) -> SavedParty {
        let guest = |id: &str| self.requester_of(id, view).map(|requester| requester.guest.to_owned());
        SavedParty {
            queue: view.queue.iter().map(|&id| SavedQueueEntry { song_id: id.to_owned(), guest: guest(id) }).collect(),
            requests: self.waiting().into_iter().map(|r| SavedRequest { song_id: r.song_id, guest: r.guest, at: r.at }).collect(),
        }
    }

    /// The evening is over: nothing is asked for any more, and no phone lists what it asked for.
    pub fn end_evening(&mut self) {
        // The numbers go on, so that an open page cannot cancel another evening's request.
        *self = Self { taken_down: self.taken_down, ..Self::default() };
    }

    /// A guest asks. The app has checked that the song is offered.
    pub fn request(&mut self, new: NewRequest, now: DateTime<Utc>, view: QueueView) -> Result<(), Refusal> {
        if let Some(before) = self.before.iter().find(|r| r.song_id == new.song_id) {
            return Err(Refusal::RequestedBy(before.guest.clone()));
        }

        self.taken_down += 1;
        self.book.add(self.taken_down.to_string(), new, now, view).map(drop)
    }

    /// The guest changed their mind. `false`: not theirs, or the host has decided.
    pub fn cancel(&mut self, id: &str, client_id: &str) -> bool {
        self.book.cancel(id, client_id)
    }

    /// The host takes it. Returns the song, which the app then puts into the queue or has just loaded into the Game Player,
    /// and after that calls [`observe`](Self::observe).
    pub fn accept(&mut self, id: &str) -> Option<String> {
        if let Some(DeskRequest { song_id, guest, .. }) = self.take_from_before(id) {
            self.carried.insert(song_id.clone(), guest);
            return Some(song_id);
        }

        self.book.accept(id).map(|r| r.song_id.clone())
    }

    /// `false`: there is no such request.
    pub fn dismiss(&mut self, id: &str) -> bool {
        self.take_from_before(id).is_some() || self.book.dismiss(id).is_some()
    }

    fn take_from_before(&mut self, id: &str) -> Option<DeskRequest> {
        let at = self.before.iter().position(|r| r.id == id)?;
        Some(self.before.remove(at))
    }

    /// The queue or the loaded song is another one: an accepted request that was on stage counts as sung afterwards, and
    /// a name from before a restart goes with its song.
    pub fn observe(&mut self, view: QueueView) {
        self.book.observe(view.loaded_song_id);
        self.carried.retain(|id, _| is_there(id, view));
    }

    /// What the host has to decide: this session's requests in their order, then the ones from before.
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

    pub fn find(&self, id: &str) -> Option<DeskRequest> {
        self.waiting().into_iter().find(|r| r.id == id)
    }

    /// For the queue and the Game Player, so the host can call the singer up.
    pub fn requester_of(&self, song_id: &str, view: QueueView) -> Option<Requester<'_>> {
        let guest = self.book.requester_of(song_id, view).map(|guest| Requester { guest, from_before: false });
        guest.or_else(|| {
            let guest = self.carried.get(song_id).filter(|_| is_there(song_id, view))?;
            Some(Requester { guest, from_before: true })
        })
    }

    /// For [`GuestState::taken`](crate::GuestState::taken): songs nobody should ask for now, because they wait for the
    /// host, are queued or on stage.
    pub fn taken(&self, view: QueueView) -> HashMap<String, String> {
        let mut taken: HashMap<String, String> =
            self.waiting().into_iter().map(|r| (r.song_id, "requested".to_owned())).collect();
        let coming = view.queue.iter().skip(view.active_index.map_or(0, |active| active + 1));
        taken.extend(coming.enumerate().map(|(i, &id)| (id.to_owned(), in_queue(i + 1))));
        taken.extend(view.loaded_song_id.map(|id| (id.to_owned(), "onstage".to_owned())));
        taken
    }

    /// For [`GuestState::mine`](crate::GuestState::mine): the phone's requests, the newest first.
    pub fn mine(&self, client_id: &str, view: QueueView, find: impl Fn(&str) -> Option<Song>) -> Vec<MyRequest> {
        let requests: Vec<_> = self.book.of(client_id).collect();
        let mine = requests.into_iter().rev().map(|r| {
            let status = r.status(view);
            let (title, artist) = find(&r.song_id).map(|song| (song.title, song.artist)).unwrap_or_default();
            MyRequest {
                id: r.id.clone(),
                song_id: r.song_id.clone(),
                title,
                artist,
                status: match status {
                    GuestRequestStatus::Waiting => "waiting".to_owned(),
                    GuestRequestStatus::Queued { position } => in_queue(position),
                    GuestRequestStatus::OnStage => "onstage_now".to_owned(),
                    GuestRequestStatus::Sung => "sung".to_owned(),
                    GuestRequestStatus::Declined => "declined".to_owned(),
                },
                can_cancel: status == GuestRequestStatus::Waiting,
            }
        });
        mine.collect()
    }
}

/// In the queue or on stage.
fn is_there(song_id: &str, view: QueueView) -> bool {
    view.loaded_song_id == Some(song_id) || view.queue.contains(&song_id)
}

/// `position` 1 = next.
fn in_queue(position: usize) -> String {
    if position == 1 { "upnext".to_owned() } else { format!("queue|{position}") }
}
