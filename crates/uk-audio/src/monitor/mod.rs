//! What goes to the speaker besides the song: the microphones, test sync's clicks, the calibration's tone.

mod latency_test;
mod monitor_mixer;
mod sync_clicks;

pub use latency_test::{LatencyResult, LatencyTest};
pub use monitor_mixer::MonitorMixer;
pub use sync_clicks::{FirstClick, SyncClicks};
