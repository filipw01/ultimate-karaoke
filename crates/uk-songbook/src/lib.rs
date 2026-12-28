//! The phone page for choosing songs, sharing microphones and controlling the evening.
//!
//! [`Songbook`] is what the app starts and stops: the web server and its settings. The app answers for
//! the library, the queue and playback through [`SongbookBackend`], and keeps the guests' requests in a [`RequestDesk`].

mod addresses;
mod backend;
mod browser;
mod certificate;
mod catalog;
mod connections;
mod controls;
mod covers;
mod evening;
mod game_command;
pub mod making;
mod mics;
mod opened_page;
mod openings;
mod phone_port;
mod phone_texts;
mod phone_track;
mod preview_clips;
mod process;
mod queue_add;
mod ranges;
mod request_desk;
pub mod room;
mod server;
mod song_facts;
mod song_streams;
mod songbook;
mod tonight;
mod wrong_pins;

pub use addresses::local_addresses;
pub use backend::{
    BackgroundAction, EveningNotEnded, GuestRating, GuestRefusal, GuestSong, GuestState, MyRequest, OnStageSong, PhoneControls,
    PhoneLane, PhoneRefused, PhoneSession, PhoneSessionSinger, PhoneSessionSong, PhoneSessionSummary, PhoneSingerScore,
    PhoneStart, PhoneTime, Preview, QueueSong, RatingCard, SongbookBackend,
};
pub use catalog::LibraryVersion;
pub use controls::{GameSwitches, PhoneNamed};
pub use covers::{COVERS_CAP_BYTES, Cover, CoverFile, CoverWidth, Covers};
pub use evening::{PhoneSinger, SingerChange, SingerRefused};
pub use game_command::{ControlAction, GameCommand};
pub use mics::{AskMine, MicCommand, MicRefused, MicsNow, NextPlan, PhoneMic, PhonePlan, PhoneSlot, PhoneTake};
pub use phone_port::PhoneMicrophones;
pub use phone_texts::{LANGUAGES, PhoneTexts};
pub use phone_track::{AudioProbe, PhoneAudio, PhoneTrack};
pub use preview_clips::{ClipChoice, ClipInput, PreviewClips, clip_arguments};
pub use queue_add::{QueueAdd, QueueRefused, checked, everybody, most_singers};
pub use request_desk::{DeskRequest, RequestDesk, Requester};
pub use song_facts::{AllNumbers, SongNumbers, SongWords, WordsLine};
pub use songbook::{OnSongbookChanged, Songbook, SongbookStatus};
pub use tonight::{TonightScores, TonightSinger};

/// The pages as they are served, for checks against the server.
pub mod pages {
    /// `sofa.rs` joins it from its parts.
    pub const SOFA: &str = include!("../pages/sofa.rs");
    /// What only five and more microphones need: a script of its own, so that the page stays small for everybody else.
    pub const EIGHT: &str = include!("../pages/eight.rs");
    /// What a phone as a microphone needs: a script asked for then, and two that run as threads of their own.
    pub const PHONE: &str = include!("../pages/phone.rs");
    pub const PHONE_SENDER: &str = include!("../pages/phone_sender.rs");
    pub const PHONE_WORKLET: &str = include!("../pages/phone_worklet.rs");
    /// Search: the rules of `uk_core::songs::SongSearch`.
    pub const SEARCH: &str = include_str!("../pages/songbook-search.js");
    /// Both drawn by `apps/desktop/src-tauri/icons/make.sh`.
    pub const ICON: &str = include_str!("../pages/favicon.svg");
    /// For the home screen of an iPhone, which takes no SVG.
    pub const TOUCH_ICON: &[u8] = include_bytes!("../pages/apple-touch-icon.png");
    /// The page's letters by file name, each with the ones of other languages apart.
    pub const FONTS: [(&str, &[u8]); 4] = [
        ("figtree.woff2", include_bytes!("../pages/fonts/figtree.woff2")),
        ("figtree-ext.woff2", include_bytes!("../pages/fonts/figtree-ext.woff2")),
        ("bricolage.woff2", include_bytes!("../pages/fonts/bricolage.woff2")),
        ("bricolage-ext.woff2", include_bytes!("../pages/fonts/bricolage-ext.woff2")),
    ];
}
