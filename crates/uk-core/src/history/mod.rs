//! The score history: every song sung, the parties they belong to, and what can be read from them.

mod performance;
mod performance_tracker;
mod play_counts;
mod score_lines;
mod score_trend;
mod session_summary;
mod singing_session;
mod store;

pub use performance::{Performance, SingerResult};
pub use performance_tracker::PerformanceTracker;
pub use play_counts::{PlayCounts, play_counts};
pub use score_lines::{PersonLine, ScoreLines, ScorePoint};
pub use score_trend::ScoreTrend;
pub use session_summary::{BestResult, SessionSummary, SingerStats};
pub use singing_session::SingingSession;
pub use store::SingingHistoryStore;
