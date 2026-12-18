//! [`AudioBackend`](crate::AudioBackend) over PortAudio, which is loaded at runtime: from `$UK_PORTAUDIO`, next to the
//! program (macOS: or in `../Frameworks`), or from the system.

mod backend;
mod capture_cards;
mod ffi;
mod names;
mod sound_server;
mod stream;
mod watchdog;

pub use backend::{OUTPUT_BLOCK_FRAMES, PortAudioBackend, sink_output_latency_sec, use_short_pipewire_cycle};
pub use capture_cards::{capture_channels, capture_names, hw_name, locate, not_listed, owner_of};
pub use names::{is_sink_pcm, number_twins, sink_pcm, stable_id};
pub use sound_server::{STAY_ON_THE_DEVICE, Source, has_to_stay, is_sound_server, sources, stay_on_the_chosen_device};
pub use watchdog::DeviceWatchdog;
