//! [`AudioBackend`](crate::AudioBackend) over PortAudio, which is loaded at runtime: from `$UK_PORTAUDIO`, next to the
//! program (macOS: or in `../Frameworks`), or from the system.

mod backend;
mod ffi;
mod names;
mod stream;
mod watchdog;

pub use backend::{OUTPUT_BLOCK_FRAMES, PortAudioBackend, use_short_pipewire_cycle};
pub use names::{is_sink_pcm, sink_pcm, stable_id};
pub use watchdog::DeviceWatchdog;
