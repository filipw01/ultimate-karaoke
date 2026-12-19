//! The songbook, ported from Ultrastar DJ (see `PORTING.md`): guests open it on their phones, search the library and
//! ask for songs; the DJ opens the same address with `/dj` and runs the party from the phone.
//!
//! [`Songbook`] is what the app starts and stops: the web server and its settings. The app answers for
//! the library, the queue and playback through [`SongbookBackend`], and keeps the guests' requests in a [`RequestDesk`].

mod addresses;
mod backend;
mod catalog;
mod controls;
mod dj_command;
mod evening;
pub mod making;
mod mics;
mod phone_texts;
mod phone_track;
mod preview_clips;
mod process;
mod queue_add;
mod ranges;
mod request_desk;
pub mod room;
mod server;
mod song_streams;
mod songbook;
mod tonight;
mod wrong_pins;

pub use addresses::local_addresses;
pub use backend::{
    BackgroundAction, DjPlayer, DjRefused, DjSong, DjState, DjTime, GuestRating, GuestRefusal, GuestSong, GuestState, MyRequest,
    PhoneSession, PhoneSessionSinger, PhoneSessionSong, PhoneSessionSummary, PhoneSingerScore, Preview, RatingCard,
    SongbookBackend,
};
pub use catalog::LibraryVersion;
pub use controls::{GameCommand, GameSwitches, PhoneNamed};
pub use dj_command::{DjAction, DjCommand};
pub use evening::{PhoneSinger, SingerChange, SingerRefused};
pub use mics::{AskMine, MicCommand, MicRefused, MicsNow, PhoneMic, PhonePlan, PhoneTake};
pub use phone_texts::{LANGUAGES, PhoneTexts};
pub use phone_track::{AudioProbe, PhoneAudio, PhoneTrack};
pub use preview_clips::{ClipChoice, ClipInput, PreviewClips, clip_arguments};
pub use queue_add::{MOST_SINGERS, QueueAdd, QueueRefused};
pub use request_desk::{DeskRequest, RequestDesk, Requester};
pub use songbook::{OnSongbookChanged, Songbook, SongbookStatus};
pub use tonight::{TonightScores, TonightSinger};

/// The pages as they are served, for checks against the server.
pub mod pages {
    pub const GUESTS: &str = include_str!("../pages/songbook.html");
    pub const DJ: &str = include_str!("../pages/songbook-dj.html");
    /// The one page of the sofa (Phase S), served at `/sofa` while it grows; it takes `/` when it does what the others
    /// do.
    pub const SOFA: &str = include_str!("../pages/sofa.html");
    /// Used by both.
    pub const SCRIPT: &str = include_str!("../pages/phone.js");
    /// Both pages' search: the rules of `uk_core::songs::SongSearch`.
    pub const SEARCH: &str = include_str!("../pages/songbook-search.js");
}
