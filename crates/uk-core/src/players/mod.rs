//! The four player slots, their microphones and the DJ's.

mod dj_mic_config;
pub mod input_gain_scale;
pub mod mic_activity;
pub mod mic_presence;
pub mod mix_scale;
mod player_config;
mod quiet_mic_watch;

pub use dj_mic_config::DjMicConfig;
pub(crate) use player_config::clean_name;
pub use player_config::{MicBinding, MicChannelSide, PlayerConfig};
pub use quiet_mic_watch::{QuietMicHint, QuietMicWatch};
