//! The pure core of Ultimate Karaoke, ported from Ultrastar DJ's `UltrastarDJ.Core` (see `PORTING.md`).
//!
//! Songs, timing, scoring, playback rules, queue, guest requests, the game view and players — no I/O, no threads and no
//! clock: whatever touches the outside (files, time, ids) comes in as an argument or through a trait.

mod casing;

pub mod game;
pub mod history;
pub mod localization;
pub mod playback;
pub mod players;
pub mod queue;
pub mod screens;
pub mod settings;
pub mod songbook;
pub mod songs;
pub mod timing;
pub mod updates;
pub mod window_placement;
pub mod yt_dlp_version;

pub use casing::eq_ignore_case;
