//! The points over the song just sung, for its result (docs/ui, rule 15). Not from C#.

use serde::Serialize;

/// Song time between two samples: about 500 in a song of four minutes.
const STEP_SEC: f64 = 0.5;

/// What all singers' lines share. Each one's points are in [`ScoreRow::points`](super::ScoreRow::points).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreGraph {
    /// Song time where the round began and where it stopped. Pauses and the speed do not show in song time.
    pub start_sec: f64,
    pub end_sec: f64,
    /// Rising, from the start to the stop.
    pub at_sec: Vec<f64>,
    /// From and to, for each part that was jumped over.
    pub skipped: Vec<[f64; 2]>,
}

/// Writes the points down while a round runs. A new round has a new one.
#[derive(Debug)]
pub(super) struct Recorder {
    at_sec: Vec<f64>,
    /// Per singer, as many as `at_sec`.
    points: Vec<Vec<i32>>,
    skipped: Vec<[f64; 2]>,
}

impl Recorder {
    pub fn new(singers: usize, start_sec: f64) -> Self {
        Self { at_sec: vec![start_sec], points: vec![vec![0]; singers], skipped: Vec::new() }
    }

    /// In every pass; `points_of` a singer is asked only when a sample is due.
    pub fn pass(&mut self, position_sec: f64, points_of: impl Fn(usize) -> i32) {
        if position_sec >= self.last_sec() + STEP_SEC {
            self.write(position_sec, points_of);
        }
    }

    pub fn skip(&mut self, from_sec: f64, to_sec: f64, points_of: impl Fn(usize) -> i32) {
        self.write(from_sec, &points_of);
        let from_sec = self.last_sec();
        if to_sec > from_sec {
            self.skipped.push([from_sec, to_sec]);
            self.write(to_sec, points_of);
        }
    }

    /// Now, whether a sample is due or not. Time never goes back: a pass may still have the time from before a jump.
    pub fn write(&mut self, position_sec: f64, points_of: impl Fn(usize) -> i32) {
        let is_later = position_sec > self.last_sec();
        if is_later {
            self.at_sec.push(position_sec);
        }
        for (singer, points) in self.points.iter_mut().enumerate() {
            if !is_later {
                points.pop();
            }
            points.push(points_of(singer));
        }
    }

    pub fn points(&self, singer: usize) -> Vec<i32> {
        self.points[singer].clone()
    }

    pub fn graph(&self) -> ScoreGraph {
        ScoreGraph {
            start_sec: self.at_sec[0],
            end_sec: self.last_sec(),
            at_sec: self.at_sec.clone(),
            skipped: self.skipped.clone(),
        }
    }

    fn last_sec(&self) -> f64 {
        self.at_sec[self.at_sec.len() - 1]
    }
}
