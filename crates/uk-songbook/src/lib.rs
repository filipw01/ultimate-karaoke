//! The songbook, ported from Ultrastar DJ (see `PORTING.md`): guests open it on their phones, search the library and
//! ask for songs; the DJ opens the same address with `/dj` and runs the party from the phone.
//!
//! [`Songbook`] is what the app starts and stops: the web server, its settings and the public link. The app answers for
//! the library, the queue and playback through [`SongbookBackend`], and keeps the guests' requests in a [`RequestDesk`].

mod addresses;
mod backend;
mod catalog;
mod dj_command;
mod phone_audio;
mod phone_texts;
mod process;
mod request_desk;
mod server;
mod songbook;
mod tunnel;

pub use addresses::local_addresses;
pub use backend::{
    BackgroundAction, DjPlayer, DjRefused, DjSong, DjState, DjTime, GuestRefusal, GuestSong, GuestState, MyRequest,
    SongbookBackend,
};
pub use catalog::LibraryVersion;
pub use dj_command::{DjAction, DjCommand};
pub use phone_audio::PhoneAudioSource;
pub use phone_texts::{LANGUAGES, PhoneTexts};
pub use request_desk::{DeskRequest, RequestDesk, Requester};
pub use songbook::{OnSongbookEvent, PublicLink, Songbook, SongbookEvent, SongbookStatus};
pub use tunnel::{Tunnel, TunnelError, find_url};

/// The pages as they are served, for checks against the server.
pub mod pages {
    pub const GUESTS: &str = include_str!("../pages/songbook.html");
    pub const DJ: &str = include_str!("../pages/songbook-dj.html");
    /// Used by both.
    pub const SCRIPT: &str = include_str!("../pages/phone.js");
}
