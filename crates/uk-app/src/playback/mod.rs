//! Songs from the files and from YouTube: loading them, playing them for the singers and for the DJ, and their pictures
//! on the windows. The other half of Ultrastar DJ's `PlaybackService` is [`stage`](crate::stage).
//!
//! ```text
//! Media ──────── the three channels of uk-media; the speakers for the desk
//!   └ Playback ─ the song on stage: from "load" to what the stage plays, its faders, what broke it
//!   └ Preview ── the DJ's headphones
//!   └ Music ──── between the songs
//!   └ Screens ── a channel's picture in any number of windows
//! ```

mod loader;
mod media;
mod music;
mod on_stage;
mod preview;
mod problem;
mod screens;
mod song;

pub use loader::LoadError;
pub use media::Media;
pub use music::{Music, MusicHold, MusicSong, MusicView};
pub use on_stage::{Playback, PlaybackEvent, PlaybackView};
pub use preview::{Preview, PreviewView};
pub use problem::Problem;
pub use screens::{Screen, ScreenPass};
