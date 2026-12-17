use crate::LineStats;

/// What went wrong with the time of an engine's microphones since it started. For checks; nothing in the game uses it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MicPace {
    /// How often a stream fell behind: from then on it delivers everything later than before, or a piece is missing. The
    /// driver counts neither.
    pub slips: u32,
    /// All of them together.
    pub slipped_ms: f64,
    /// Between two analyses; 33 is right.
    pub longest_gap_ms: f64,
}

impl MicPace {
    pub(super) fn slipped(&mut self, ms: f64) {
        self.slips += 1;
        self.slipped_ms += ms;
    }

    pub(super) fn waited(&mut self, ms: f64) {
        self.longest_gap_ms = self.longest_gap_ms.max(ms);
    }
}

/// Finds the moments when a stream falls behind its own start. How far it is behind (the time it ran less the sound it
/// delivered) jumps with every callback that comes late; the lowest value of a second does not. If nearly all of them come
/// late just before a slip, it can be found smaller than it was, or in two parts.
#[derive(Debug, Clone, Default)]
pub struct StreamPace {
    last: LineStats,
    second: Option<Second>,
    /// The lowest value of the second before.
    before_ms: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
struct Second {
    since_sec: f64,
    lowest_ms: f64,
    looks: u32,
}

impl StreamPace {
    /// More than this from one second to the next is a slip. A microphone whose clock runs a little off stays far below.
    pub const SLIP_MS: f64 = 4.0;
    /// With fewer looks the lowest value may still be that of a late callback: the second then lasts longer.
    pub const MIN_LOOKS: u32 = 10;

    /// What the stream says of itself now. The ms it fell behind, if a second just ended that shows it.
    pub fn look(&mut self, stats: &LineStats, sample_rate_hz: f64) -> Option<f64> {
        if stats.frames < self.last.frames {
            // Another stream of the same device.
            *self = Self::default();
        }
        if stats.frames == 0 {
            return None;
        }
        self.last = *stats;
        let behind_ms = (stats.ran_sec - stats.frames as f64 / sample_rate_hz) * 1e3;
        let new = Second { since_sec: stats.ran_sec, lowest_ms: behind_ms, looks: 1 };
        let second = self.second.get_or_insert(Second { looks: 0, ..new });
        if stats.ran_sec - second.since_sec < 1.0 || second.looks < Self::MIN_LOOKS {
            second.lowest_ms = second.lowest_ms.min(behind_ms);
            second.looks += 1;
            return None;
        }

        let lowest_ms = second.lowest_ms;
        *second = new;
        let slipped_ms = lowest_ms - self.before_ms.replace(lowest_ms)?;
        (slipped_ms > Self::SLIP_MS).then_some(slipped_ms)
    }
}
