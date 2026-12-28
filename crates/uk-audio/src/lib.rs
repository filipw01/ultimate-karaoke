//! Everything that records, plays and measures sound itself, with the editor's mixer. `README.md` has the
//! measurements behind its numbers. The song on the stage is libmpv's, not ours.
//!
//! - [`PortAudioBackend`](port_audio::PortAudioBackend): devices and streams, behind the trait [`AudioBackend`].
//! - [`mics`]: one stream per microphone, a pitch per player, plugging in and out, recording to a file.
//! - [`monitor`]: the microphones on the speaker, test sync, calibration.
//! - [`phones`]: phones as microphones.
//! - [`editor`]: the editor's playback, and what it draws from a file.
//!
//! Audio callbacks allocate nothing, take no lock and log nothing; [`realtime`] checks the first in tests.

mod backend;
pub mod clock;
pub mod dsp;
pub mod editor;
pub mod mics;
pub mod monitor;
pub mod phones;
pub mod port_audio;
pub mod realtime;
pub mod wav;

pub use backend::{
    AudioBackend, AudioDevice, AudioError, AudioLine, BlockTime, InputAccess, InputCallback, LineStats, OutputCallback,
    OutputOptions,
};
