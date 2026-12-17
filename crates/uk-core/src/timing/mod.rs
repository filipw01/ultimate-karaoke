//! Beats and seconds, the playing span of a song, the speed round, and how audio latency enters the game.

pub mod beat_math;
pub mod latency_model;
mod song_timeline;
pub mod speed_round;

pub use latency_model::{MicDelay, OutputKind};
pub use song_timeline::SongTimeline;
