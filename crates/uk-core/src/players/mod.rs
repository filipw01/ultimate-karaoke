//! The four player slots, which are the microphones (D22), the singers of an evening and who takes which microphone.

mod dj_mic_config;
pub mod input_gain_scale;
pub mod mic_activity;
mod mic_check;
mod mic_plan;
pub mod mic_presence;
pub mod mix_scale;
mod player_config;
mod quiet_mic_watch;
mod singers;

pub use dj_mic_config::DjMicConfig;
pub use mic_check::{Heard, MicCheck, Swap, pass, take};
pub use mic_plan::{MicNow, MicPlan, MicTake, NextSinger, Who, plan_mics};
pub(crate) use player_config::clean_name;
pub use player_config::{MicBinding, MicChannelSide, MicColor, MicMark, PlayerConfig};
pub use quiet_mic_watch::{QuietMicHint, QuietMicWatch};
pub use singers::{EveningSinger, EveningSingers, NameRefused};
