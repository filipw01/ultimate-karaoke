//! Spike S4: the editor's audio. Everything is mixed here into one output stream, so a note tone, a metronome click and
//! the song share one sample clock. [`mixer::Mixer`] is pure (no device, no clock) and renders a WAV as well as it plays.
pub mod chart;
pub mod clock;
pub mod engine;
pub mod mixer;
pub mod song;
pub mod stretch;
pub mod timeline;
