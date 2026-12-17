//! The playback state machine, what is allowed in which state, and what the screens show.

mod game_clock;
mod meter_scale;
pub mod output_presence;
mod playback_rules;
mod playback_state;
mod stage_view;

pub use game_clock::GameClock;
pub use meter_scale::{MeterScale, mpv_amplitude};
pub use playback_rules::{MIN_SKIP_SEC, PARTY_PAUSE, PlayButton, keep_screens_awake, skip_target, sung_through};
pub use playback_state::{PlaybackEvent, PlaybackState};
pub use stage_view::StageLayer;
