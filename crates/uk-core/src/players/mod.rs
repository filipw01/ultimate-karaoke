//! The four player slots, their microphones and the DJ's.

mod dj_mic_config;
pub mod input_gain_scale;
pub mod mic_activity;
pub mod mic_presence;
mod player_config;

pub use dj_mic_config::DjMicConfig;
pub use player_config::{MicBinding, MicChannelSide, PlayerConfig};
