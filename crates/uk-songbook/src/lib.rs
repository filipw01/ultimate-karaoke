//! The songbook, ported from Ultrastar DJ (see `PORTING.md`): guests open it on their phones, search the library and
//! ask for songs; the DJ opens the same address with `/dj` and runs the party from the phone.
//!
//! [`Songbook`] is what the app starts and stops: the web server, its settings and the public link. The app answers for
//! the library, the queue and playback through [`SongbookBackend`], and keeps the guests' requests in a [`RequestDesk`].

mod addresses;
mod backend;
mod catalog;
mod dj_command;
mod phone_texts;
mod phone_track;
mod preview_clips;
mod process;
mod ranges;
mod request_desk;
mod server;
mod song_streams;
mod songbook;
mod tunnel;

pub use addresses::local_addresses;
pub use backend::{
    BackgroundAction, DjPlayer, DjRefused, DjSong, DjState, DjTime, GuestRating, GuestRefusal, GuestSong, GuestState, MyRequest,
    PhoneSession, PhoneSessionSinger, PhoneSessionSong, PhoneSessionSummary, PhoneSingerScore, Preview, RatingCard,
    SongbookBackend,
};
pub use catalog::LibraryVersion;
pub use dj_command::{DjAction, DjCommand};
pub use phone_texts::{LANGUAGES, PhoneTexts};
pub use phone_track::{AudioProbe, PhoneAudio, PhoneTrack};
pub use preview_clips::{ClipChoice, ClipInput, PreviewClips, clip_arguments};
pub use request_desk::{DeskRequest, RequestDesk, Requester};
pub use songbook::{OnSongbookEvent, PublicLink, Songbook, SongbookEvent, SongbookStatus};
pub use tunnel::{Tunnel, TunnelError, find_url};

/// The pages as they are served, for checks against the server.
pub mod pages {
    pub const GUESTS: &str = include_str!("../pages/songbook.html");
    pub const DJ: &str = include_str!("../pages/songbook-dj.html");
    /// Used by both.
    pub const SCRIPT: &str = include_str!("../pages/phone.js");
    /// Both pages' search: the rules of `uk_core::songs::SongSearch`.
    pub const SEARCH: &str = include_str!("../pages/songbook-search.js");
}
