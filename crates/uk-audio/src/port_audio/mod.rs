//! [`AudioBackend`](crate::AudioBackend) over PortAudio, which is loaded at runtime: from `$UK_PORTAUDIO`, next to the
//! program (macOS: or in `../Frameworks`), or from the system.

mod backend;
mod capture_cards;
mod ffi;
mod names;
mod stream;
mod watchdog;

pub use backend::{OUTPUT_BLOCK_FRAMES, PortAudioBackend, sink_output_latency_sec, use_short_pipewire_cycle};
pub use capture_cards::{capture_names, hw_name, locate};
pub use names::{is_sink_pcm, number_twins, sink_pcm, stable_id};
pub use watchdog::DeviceWatchdog;
