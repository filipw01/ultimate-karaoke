//! Puts a phone's samples where they were sung. Nothing here reads a clock or knows a network, so a five-minute song is
//! tested in a moment (`sim`).
//!
//! Three clocks: the phone's converter (its sample count), the phone's `performance.now()`, and the core's. The page stamps
//! every block with the second, so the step from the first to the second never sees the network; questions and answers
//! give the step to the third. What a block's arrival says about time is not used at all.

use crate::clock_fit::ClockFit;

/// What comes out, whatever the phone records with.
pub const OUT_RATE: f64 = 48_000.0;
/// Kept of what arrived, seconds.
const KEPT_SEC: f64 = 6.0;
/// Below this the way out bends towards a better estimate; above it jumps.
const JUMP_MS: f64 = 15.0;
/// How fast it bends: 1 ms in a second, 1.7 cents.
const BEND: f64 = 0.001;
/// So many blocks in a row that are all this late in the phone itself: it recorded nothing for a while.
const STEP_BLOCKS: usize = 15;
/// Chrome puts in or leaves out 10 ms at a time when its microphone and its speaker run out of step.
const STEP_MS: f64 = 4.0;
/// An answer that is off by more than it can be, and this.
const SYNC_STEP_MS: f64 = 10.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacerStats {
    pub blocks: u64,
    /// Came when their time to be heard had begun.
    pub late_blocks: u64,
    pub out_frames: u64,
    /// Heard as silence because nothing was there.
    pub missing_frames: u64,
    /// The way out moved at once instead of bending.
    pub jumps: u32,
    /// The phone's recording stood still, or one of its clocks did.
    pub steps: u32,
    pub round_trip_ms: f64,
    /// Of the phone's converter against the core's clock.
    pub drift_ppm: f64,
}

pub struct Placer {
    rate: f64,
    stream: u32,
    /// By sample count; NaN: not there.
    ring: Box<[f32]>,
    /// One behind the newest sample.
    end: i64,
    /// Sample count → the phone's clock.
    recorded: ClockFit,
    lateness: [f64; STEP_BLOCKS],
    /// The phone's clock → the core's.
    synced: ClockFit,
    /// The next sample to go out, a fraction of the phone's count.
    at: Option<f64>,
    pub stats: PlacerStats,
    /// For the lab: what came, by sample count, before any placing.
    pub raw: Option<Vec<f32>>,
}

impl Placer {
    pub fn new(rate: f64) -> Self {
        Self {
            rate,
            stream: 0,
            ring: vec![f32::NAN; (rate * KEPT_SEC) as usize].into(),
            end: 0,
            recorded: ClockFit::default(),
            lateness: [0.0; STEP_BLOCKS],
            synced: ClockFit::default(),
            at: None,
            stats: PlacerStats::default(),
            raw: None,
        }
    }

    /// The phone asked at `asked_ms`, the core answered at `answered_ms` (its own clock), the phone had it at `had_ms`.
    pub fn sync(&mut self, asked_ms: f64, answered_ms: f64, had_ms: f64) {
        let round_trip_ms = had_ms - asked_ms;
        if !(0.0..5000.0).contains(&round_trip_ms) || !answered_ms.is_finite() {
            return;
        }
        let (x, y, unsure_ms) = ((asked_ms + had_ms) / 2.0, answered_ms - (asked_ms + had_ms) / 2.0, round_trip_ms / 2.0);
        // The answer lies between question and receipt, so more than that is no bad luck: a clock stood still.
        if self.synced.line().is_some_and(|line| (y - line.at(x)).abs() > unsure_ms + SYNC_STEP_MS) {
            self.synced.restart();
            self.stats.steps += 1;
        }
        self.synced.add(x, y, unsure_ms);
        self.stats.round_trip_ms = round_trip_ms;
    }

    /// `first`: the count of the first sample since the stream began. `stamp_ms`: the phone's clock when the page got the
    /// block, so a moment after its last sample. `stream`: a higher one is a new recording that counts from 0 again.
    pub fn block(&mut self, stream: u32, first: i64, stamp_ms: f64, samples: impl ExactSizeIterator<Item = f32>) {
        let (count, end) = (samples.len() as i64, first + samples.len() as i64);
        if stream < self.stream || count == 0 || count > self.ring.len() as i64 || first < 0 || !stamp_ms.is_finite() {
            return;
        }
        if stream > self.stream {
            self.stream = stream;
            self.ring.fill(f32::NAN);
            self.end = 0;
            self.recorded.restart();
            self.at = None;
        }

        let x = end as f64 / self.rate * 1e3;
        let y = stamp_ms - x;
        let late = self.recorded.line().map_or(0.0, |line| y - line.at(x));
        self.lateness.rotate_left(1);
        self.lateness[STEP_BLOCKS - 1] = late;
        // Never early, so one early block is enough; late ones only if there is none among them that is not.
        if late < -STEP_MS || self.lateness.iter().all(|late| *late > STEP_MS) {
            self.recorded.restart();
            self.lateness = [0.0; STEP_BLOCKS];
            self.stats.steps += 1;
            // The sound itself has a break here, so the way out need not bend.
            self.at = None;
        }
        self.recorded.add(x, y, 0.0);

        self.stats.blocks += 1;
        if self.at.is_some_and(|at| (first as f64) < at) {
            self.stats.late_blocks += 1;
        }
        let kept = self.ring.len() as i64;
        // What was skipped is silence, not the sound of six seconds ago.
        for n in self.end.max(first - kept)..first {
            self.ring[(n % kept) as usize] = f32::NAN;
        }
        for (n, sample) in (first..).zip(samples) {
            if let Some(raw) = self.raw.as_mut().filter(|raw| (n as usize) < raw.capacity()) {
                raw.resize(raw.len().max(n as usize + 1), 0.0);
                raw[n as usize] = sample;
            }
            if n >= self.end - kept {
                self.ring[(n % kept) as usize] = sample;
            }
        }
        self.end = self.end.max(end);
    }

    /// The core's time (ms) of a sample count, `None` until both steps are known.
    pub fn core_ms(&self, count: f64) -> Option<f64> {
        let audio_ms = count / self.rate * 1e3;
        let phone_ms = audio_ms + self.recorded.line()?.at(audio_ms);
        Some(phone_ms + self.synced.line()?.at(phone_ms))
    }

    /// How far the core's clock is ahead of the phone's by the newest question: for a check against the truth.
    pub fn clock_step_ms(&self) -> Option<f64> {
        self.synced.line().map(|line| line.latest())
    }

    /// The other way round.
    fn count_at(&self, core_ms: f64) -> Option<f64> {
        let (recorded, synced) = (self.recorded.line()?, self.synced.line()?);
        // The slopes are some millionths: two rounds are exact.
        let mut phone_ms = core_ms - synced.at(core_ms);
        for _ in 0..3 {
            phone_ms = core_ms - synced.at(phone_ms);
        }
        let mut audio_ms = phone_ms - recorded.at(phone_ms);
        for _ in 0..3 {
            audio_ms = phone_ms - recorded.at(audio_ms);
        }
        Some(audio_ms * self.rate / 1e3)
    }

    /// What was sung from `core_ms` on, at [`OUT_RATE`]. Call it for one piece after the other. Allocates nothing.
    pub fn render(&mut self, core_ms: f64, out: &mut [f32]) {
        self.stats.out_frames += out.len() as u64;
        let frames = out.len() as f64;
        let ends = (self.count_at(core_ms), self.count_at(core_ms + frames / OUT_RATE * 1e3));
        let (Some(from), Some(to)) = ends else {
            out.fill(0.0);
            self.stats.missing_frames += out.len() as u64;
            return;
        };
        let steady = to - from;
        self.stats.drift_ppm = (steady / frames * OUT_RATE / self.rate - 1.0) * 1e6;
        let mut at = self.at.unwrap_or(from);
        let mut length = steady;
        let off = from - at;
        if off.abs() > JUMP_MS / 1e3 * self.rate {
            at = from;
            self.stats.jumps += 1;
        } else {
            length += off.clamp(-steady * BEND, steady * BEND);
        }
        let step = length / frames;
        for (n, out) in out.iter_mut().enumerate() {
            *out = self.sample(at + n as f64 * step).unwrap_or_else(|| {
                self.stats.missing_frames += 1;
                0.0
            });
        }
        self.at = Some(at + length);
    }

    fn kept(&self, count: i64) -> f32 {
        let kept = self.ring.len() as i64;
        if (self.end - kept..self.end).contains(&count) && count >= 0 { self.ring[(count % kept) as usize] } else { f32::NAN }
    }

    /// Between samples a cubic (Catmull-Rom), at the edge of a hole a straight line.
    fn sample(&self, at: f64) -> Option<f32> {
        let whole = at.floor();
        let (n, t) = (whole as i64, at - whole);
        let [before, a, b, after] = [-1, 0, 1, 2].map(|by| f64::from(self.kept(n + by)));
        if a.is_nan() || b.is_nan() {
            return None;
        }
        if before.is_nan() || after.is_nan() {
            return Some((a + (b - a) * t) as f32);
        }
        let bend = t * (b - before + t * (2.0 * before - 5.0 * a + 4.0 * b - after + t * (3.0 * (a - b) + after - before)));
        Some((a + 0.5 * bend) as f32)
    }
}
