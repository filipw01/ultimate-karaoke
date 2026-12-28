//! Microphones: one stream per device, a pitch per player, plugging in and out, recording to a file.

mod device_watch;
mod mic_engine;
mod mic_input;
mod mic_pace;
mod mic_pipeline;
mod recorder;
mod voice;
mod worker;

pub use device_watch::{DeviceWatch, offered_inputs};
pub use mic_engine::{MicEngine, MicEvent, MicSlot, input_callback};
pub use mic_input::{GATE_BLOCK, MicInput};
pub use mic_pace::{MicPace, StreamPace};
pub use mic_pipeline::{ANALYSIS_WINDOW, MicPipeline, PitchSample};
pub(crate) use mic_pipeline::{MIN_CLARITY, is_silent};
pub use recorder::{Recorder, Take};
pub use voice::{
    CLEARLY_LOUDER_DB, CLEARLY_RISEN_DB, FLOOR_TICKS, HEARD_TICKS, LOUDER_AGAIN_DB, OwnPitch, VOICED_CLARITY, VoiceEvent, Voices,
    WINDOW_TICKS,
};

/// How often the pitch is read (30 Hz). The calibration measures with the same rhythm.
pub(crate) const ANALYZE_PERIOD: std::time::Duration = std::time::Duration::from_millis(33);
