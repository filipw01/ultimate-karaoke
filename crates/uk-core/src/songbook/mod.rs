//! The songbook guests open on their phones: what it lists, what they asked for, and its address.

mod guest_requests;
mod lookup_allowance;
pub mod phone_mp3;
pub mod preview_clip;
pub mod preview_clip_cache;
mod rating_rounds;
mod songbook_address;
mod songbook_catalog;

pub use guest_requests::{GuestRequest, GuestRequestStatus, GuestRequests, NewRequest, QueueView, Refusal};
pub use lookup_allowance::LookupAllowance;
pub use phone_mp3::ByteRange;
pub use preview_clip::{PreviewAttempt, PreviewMedia, PreviewSource, PreviewStart, PreviewStartReason};
pub use rating_rounds::{RatingRound, RatingRounds};
pub use songbook_address::{LocalAddress, best_address};
pub use songbook_catalog::{SongbookCatalog, SongbookEntry};
