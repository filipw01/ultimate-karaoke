use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize, Serializer};

/// Where a guest's request stands, as their phone shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status")]
pub enum GuestRequestStatus {
    /// The DJ has not decided yet; the guest may still cancel.
    Waiting,
    /// Accepted, in the queue after the current song. `position` 1 = next.
    Queued { position: usize },
    /// Loaded in the Game Player — the guest is up. Only while it is loaded: the DJ may load the next song from the
    /// library, so the queue's active entry alone does not say who is on stage.
    OnStage,
    /// Was on stage and the queue moved on.
    Sung,
    /// The DJ dismissed it, or removed it from the queue before it was sung.
    Declined,
}

/// What a guest sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRequest<'a> {
    pub song_id: &'a str,
    pub guest: &'a str,
    /// A random id their phone keeps, so "my requests" survive a renamed guest.
    pub client_id: &'a str,
}

/// A song a guest asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestRequest {
    pub id: String,
    pub song_id: String,
    pub guest: String,
    pub client_id: String,
    pub at: DateTime<Utc>,
    accepted: bool,
    dismissed: bool,
    /// Its song has been the loaded one at least once since it was accepted.
    was_on_stage: bool,
}

/// The DJ's side as the requests see it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QueueView<'a> {
    /// Song ids in queue order.
    pub queue: &'a [&'a str],
    /// The queue's active entry.
    pub active_index: Option<usize>,
    /// The song in the Game Player.
    pub loaded_song_id: Option<&'a str>,
}

impl QueueView<'_> {
    /// How many entries after the active one the song comes (1 = next). Entries up to the active one are already sung.
    fn position_of(&self, song_id: &str) -> Option<usize> {
        let first = self.active_index.map_or(0, |active| active + 1);
        self.queue.iter().skip(first).position(|&id| id == song_id).map(|i| i + 1)
    }
}

/// Why a request was not taken. Guests get it as a code their phone shows in its language ("queued|2",
/// "requested_by|Anna").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    OnStage,
    Queued {
        position: usize,
    },
    /// The same guest already asked for it.
    Mine,
    RequestedBy(String),
    Limit,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OnStage => f.write_str("onstage"),
            Self::Queued { position } => write!(f, "queued|{position}"),
            Self::Mine => f.write_str("mine"),
            Self::RequestedBy(guest) => write!(f, "requested_by|{guest}"),
            Self::Limit => write!(f, "limit|{}", GuestRequests::MAX_OPEN_PER_GUEST),
        }
    }
}

impl Serialize for Refusal {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl GuestRequest {
    pub fn is_waiting(&self) -> bool {
        !self.accepted && !self.dismissed
    }

    pub fn status(&self, view: QueueView) -> GuestRequestStatus {
        if self.dismissed {
            return GuestRequestStatus::Declined;
        }

        if !self.accepted {
            return GuestRequestStatus::Waiting;
        }

        if view.loaded_song_id == Some(&self.song_id) {
            return GuestRequestStatus::OnStage;
        }

        // The active entry is done once something else is loaded: only later entries are still to come.
        match view.position_of(&self.song_id) {
            Some(position) => GuestRequestStatus::Queued { position },
            None if self.was_on_stage => GuestRequestStatus::Sung,
            None => GuestRequestStatus::Declined,
        }
    }
}

/// The songbook's requests for one party: no song requested twice or while already queued, at most
/// [`MAX_OPEN_PER_GUEST`](Self::MAX_OPEN_PER_GUEST) open requests per guest, cancel while waiting, and the status of each
/// request read from the DJ's queue and the song loaded in the Game Player.
#[derive(Debug, Clone, Default)]
pub struct GuestRequests {
    all: Vec<GuestRequest>,
}

impl GuestRequests {
    pub const MAX_OPEN_PER_GUEST: usize = 3;

    pub fn waiting(&self) -> impl Iterator<Item = &GuestRequest> {
        self.all.iter().filter(|r| r.is_waiting())
    }

    pub fn get(&self, id: &str) -> Option<&GuestRequest> {
        self.all.iter().find(|r| r.id == id)
    }

    /// `id` is a new unique id for the request.
    pub fn add(&mut self, id: String, new: NewRequest, now: DateTime<Utc>, view: QueueView) -> Result<&GuestRequest, Refusal> {
        if view.loaded_song_id == Some(new.song_id) {
            return Err(Refusal::OnStage);
        }

        if let Some(position) = view.position_of(new.song_id) {
            return Err(Refusal::Queued { position });
        }

        if let Some(pending) = self.waiting().find(|r| r.song_id == new.song_id) {
            return Err(if pending.client_id == new.client_id {
                Refusal::Mine
            } else {
                Refusal::RequestedBy(pending.guest.clone())
            });
        }

        use GuestRequestStatus::{OnStage, Queued, Waiting};
        let is_open = |r: &GuestRequest| matches!(r.status(view), Waiting | Queued { .. } | OnStage);
        if self.of(new.client_id).filter(|r| is_open(r)).count() >= Self::MAX_OPEN_PER_GUEST {
            return Err(Refusal::Limit);
        }

        let added = self.all.len();
        self.all.push(GuestRequest {
            id,
            song_id: new.song_id.to_owned(),
            guest: new.guest.to_owned(),
            client_id: new.client_id.to_owned(),
            at: now,
            accepted: false,
            dismissed: false,
            was_on_stage: false,
        });
        Ok(&self.all[added])
    }

    /// Only the guest's own, and only while the DJ has not decided.
    pub fn cancel(&mut self, id: &str, client_id: &str) -> bool {
        let index = self.all.iter().position(|r| r.id == id && r.client_id == client_id && r.is_waiting());
        index.map(|i| self.all.remove(i)).is_some()
    }

    /// `None` when there is no such waiting request.
    pub fn accept(&mut self, id: &str) -> Option<&GuestRequest> {
        let request = self.waiting_mut(id)?;
        request.accepted = true;
        Some(request)
    }

    /// `None` when there is no such waiting request.
    pub fn dismiss(&mut self, id: &str) -> Option<&GuestRequest> {
        let request = self.waiting_mut(id)?;
        request.dismissed = true;
        Some(request)
    }

    fn waiting_mut(&mut self, id: &str) -> Option<&mut GuestRequest> {
        self.all.iter_mut().find(|r| r.id == id && r.is_waiting())
    }

    /// Call after every queue change and song load: remembers which accepted requests have been on stage (→ later
    /// "sung").
    pub fn observe(&mut self, loaded_song_id: Option<&str>) {
        for r in self.all.iter_mut().filter(|r| r.accepted && Some(r.song_id.as_str()) == loaded_song_id) {
            r.was_on_stage = true;
        }
    }

    /// The requests of one phone.
    pub fn of(&self, client_id: &str) -> impl Iterator<Item = &GuestRequest> {
        self.all.iter().filter(move |r| r.client_id == client_id)
    }

    /// Who asked for a queued or on-stage song — shown in the DJ's queue and the Game Player so they can call the singer
    /// up.
    pub fn requester_of(&self, song_id: &str, view: QueueView) -> Option<&str> {
        use GuestRequestStatus::{OnStage, Queued};
        let request =
            self.all.iter().rev().find(|r| r.song_id == song_id && matches!(r.status(view), Queued { .. } | OnStage))?;
        Some(&request.guest)
    }
}
