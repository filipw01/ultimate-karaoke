use chrono::{DateTime, Utc};

use crate::playback::PlaybackState;

/// Follows the playback states and says when a [`Performance`](super::Performance) is complete: a song that started
/// playing and reached the score screen, however it got there (its end, Stop, a lost mic or display). A stop during the
/// 3-2-1 sang nothing and is none; pausing does not end one; the song once more from the score screen is a new one.
#[derive(Debug, Default)]
pub struct PerformanceTracker {
    started_utc: Option<DateTime<Utc>>,
}

impl PerformanceTracker {
    /// The state now. When it completes a performance: when its song started.
    pub fn next(&mut self, state: PlaybackState, now_utc: DateTime<Utc>) -> Option<DateTime<Utc>> {
        match state {
            PlaybackState::Playing => {
                self.started_utc.get_or_insert(now_utc);
                None
            }
            PlaybackState::Paused => None,
            PlaybackState::Score => self.started_utc.take(),
            _ => {
                self.started_utc = None;
                None
            }
        }
    }
}
