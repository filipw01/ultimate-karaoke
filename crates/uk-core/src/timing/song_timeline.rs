use serde::{Deserialize, Serialize};

use super::beat_math;
use crate::songs::Song;

/// The playing span of a song in game time (0 = audio start, the video gap is already taken out). Drives elapsed /
/// remaining / progress on the beamers. Start = `#START`; end = the earliest of `#END` and the media's own length — the
/// outro after the last note belongs to the song. Only with neither known: the last note + a tail. Times outside the
/// span clamp.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongTimeline {
    pub start_sec: f64,
    pub end_sec: f64,
}

impl SongTimeline {
    /// - `last_beat`: beat where the last note ends.
    /// - `tail_sec`: how long to play on after the last note when the song gives no end at all.
    /// - `media_length_sec`: media length in game time (file length minus `#VIDEOGAP` when the video is the audio);
    ///   `None` when not known yet.
    pub fn new(song: &Song, last_beat: i32, tail_sec: f64, media_length_sec: Option<f64>) -> Self {
        let start_sec = song.start_sec.unwrap_or(0.0).max(0.0);
        let tagged_end_sec = song.end_ms.filter(|&ms| ms > 0.0).map(|ms| ms / 1000.0);
        let media_end_sec = media_length_sec.filter(|&sec| sec > 0.0);
        let end_sec = match (tagged_end_sec, media_end_sec) {
            (Some(tagged), Some(media)) => tagged.min(media),
            (Some(known), None) | (None, Some(known)) => known,
            (None, None) => beat_math::seconds_at(f64::from(last_beat), song.bpm, song.gap_ms) + tail_sec,
        };
        Self { start_sec, end_sec: end_sec.max(start_sec) }
    }

    pub fn length_sec(&self) -> f64 {
        (self.end_sec - self.start_sec).max(0.0)
    }

    pub fn elapsed_sec(&self, game_time_sec: f64) -> f64 {
        (game_time_sec - self.start_sec).clamp(0.0, self.length_sec())
    }

    pub fn remaining_sec(&self, game_time_sec: f64) -> f64 {
        (self.end_sec - game_time_sec).clamp(0.0, self.length_sec())
    }

    pub fn fraction(&self, game_time_sec: f64) -> f64 {
        if self.length_sec() > 0.0 { self.elapsed_sec(game_time_sec) / self.length_sec() } else { 0.0 }
    }
}
