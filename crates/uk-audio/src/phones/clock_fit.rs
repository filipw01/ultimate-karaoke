//! How two clocks relate, from measurements that are often late and never early.

use std::collections::VecDeque;

/// Kept: a minute, one point a second. Long enough to see a drift of a few ppm, short enough to follow a warming phone.
const POINTS: usize = 60;
/// How far apart two clocks usually run (one standard deviation). Holds the slope near 0 until there is evidence.
const USUAL_DRIFT: f64 = 100e-6;

#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
    /// How wrong `y` may be, ms.
    unsure_ms: f64,
}

/// `y` (ms one clock is ahead of the other) over `x` (ms of the first clock): a straight line through the best measurement
/// of every second.
#[derive(Default)]
pub struct ClockFit {
    points: VecDeque<Point>,
    /// The second that is not over yet: where it began, and its best measurement.
    open: Option<(f64, Point)>,
    line: Option<Line>,
}

#[derive(Clone, Copy, Default)]
pub struct Line {
    x: f64,
    y: f64,
    pub slope: f64,
    newest: f64,
}

impl Line {
    pub fn latest(&self) -> f64 {
        self.at(self.newest)
    }

    pub fn at(&self, x: f64) -> f64 {
        self.y + (x - self.x) * self.slope
    }
}

impl ClockFit {
    /// The smaller `unsure_ms` wins within a second; of two alike the smaller `y`.
    pub fn add(&mut self, x: f64, y: f64, unsure_ms: f64) {
        let new = Point { x, y, unsure_ms };
        match &mut self.open {
            Some((since, best)) if (0.0..1000.0).contains(&(x - *since)) => {
                if (unsure_ms, y) < (best.unsure_ms, best.y) {
                    *best = new;
                }
            }
            open => {
                if let Some((_, best)) = open.replace((x, new)) {
                    self.points.push_back(best);
                    if self.points.len() > POINTS {
                        self.points.pop_front();
                    }
                }
            }
        }
        self.fit();
    }

    /// One of the clocks jumped: what was measured before is worth nothing.
    pub fn restart(&mut self) {
        *self = Self::default();
    }

    pub fn line(&self) -> Option<Line> {
        self.line
    }

    /// Weighted least squares, with a slope of 0 as one more, weak measurement.
    fn fit(&mut self) {
        let all = || self.points.iter().copied().chain(self.open.map(|(_, best)| best));
        let surest = all().map(|p| p.unsure_ms).fold(f64::MAX, f64::min);
        // What the surest one is unsure of too is the same for all: a constant, not noise.
        let weighted = || all().map(|p| (p, 1.0 / (0.5 + p.unsure_ms - surest).powi(2)));
        let sum: f64 = weighted().map(|(_, w)| w).sum();
        if sum == 0.0 {
            return;
        }
        let x = weighted().map(|(p, w)| p.x * w).sum::<f64>() / sum;
        let y = weighted().map(|(p, w)| p.y * w).sum::<f64>() / sum;
        let up: f64 = weighted().map(|(p, w)| w * (p.x - x) * (p.y - y)).sum();
        let across: f64 = weighted().map(|(p, w)| w * (p.x - x).powi(2)).sum();
        let newest = all().map(|p| p.x).fold(f64::MIN, f64::max);
        self.line = Some(Line { x, y, slope: up / (across + USUAL_DRIFT.powi(-2)), newest });
    }
}
