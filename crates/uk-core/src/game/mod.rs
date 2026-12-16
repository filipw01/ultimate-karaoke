//! Scoring, pitch matching, the note lane, duets and the score screen's places.

mod difficulty;
pub mod duet_voices;
mod game_session;
pub mod note_lane_geometry;
pub mod phrase_rating;
pub mod pitch_matching;
mod pitch_ring_buffer;
mod playback_mode;
mod player_scorer;
pub mod podium;
pub mod score_rules;

pub use difficulty::Difficulty;
pub use duet_voices::{DuetChoice, Singer};
pub use game_session::{GamePlayer, GameSession, NoNotes, Standing};
pub use pitch_ring_buffer::PitchRingBuffer;
pub use playback_mode::PlaybackMode;
pub use player_scorer::{PitchTick, PlayerScorer};
