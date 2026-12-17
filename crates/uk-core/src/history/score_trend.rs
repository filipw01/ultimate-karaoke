use serde::{Deserialize, Serialize};

use super::{Performance, SingerResult, score_lines};

/// A singer's graph on the score screen: their last counted songs, across sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreTrend {
    /// 0–1, oldest first; empty without a counted song.
    pub shares: Vec<f64>,
    /// The last one is the song just sung. Otherwise that one does not count ([`Performance::counted_singers`]).
    pub ends_with_this_song: bool,
}

impl ScoreTrend {
    /// As many as are still readable from across a room.
    pub const MAX_SONGS: usize = 10;

    /// - `history`: every song sung, `sung` included.
    /// - `sung`: the song just sung, `singer` one of its singers.
    pub fn of<'a>(history: impl IntoIterator<Item = &'a Performance>, sung: &Performance, singer: &SingerResult) -> Self {
        let key = singer.person_key();
        let (_, people) = score_lines::lines(history);
        let points = people.into_iter().find(|p| p.person_key == key).map(|p| p.points).unwrap_or_default();
        Self {
            shares: points[points.len().saturating_sub(Self::MAX_SONGS)..].iter().map(|p| p.share).collect(),
            ends_with_this_song: sung.counted_singers().any(|s| s == singer),
        }
    }
}
