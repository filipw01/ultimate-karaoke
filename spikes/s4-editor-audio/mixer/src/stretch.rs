//! Time stretching with the pitch kept: WSOLA with pinned beats. 21 ms grains, half overlapped; each is taken from the
//! place within ±15 ms of the mapped position where it continues the one before best. A grain over a *pin* (a sample
//! something is scheduled on) is taken from exactly the mapped position, so there the output is the song, sample for
//! sample. The stems are in memory, so every position can be read at once: no latency, no warm-up after a seek.
use crate::song::Song;
use crate::timeline::Timeline;

/// Half a grain: the output is made in pieces of this size.
pub const HOP: usize = 512;
const H: i64 = HOP as i64;
/// The search is tuned in samples for 44.1–48 kHz.
const REACH: i64 = 720;
const COARSE: usize = 4;
/// Grains before a pin that share the phase difference.
const LOOK_AHEAD: i64 = 5;
/// Half a period of the lowest voice (60 Hz).
const MAX_LAG: i64 = 400;
/// The last samples before the loop's end fade over into the ones before its start: no click, and the first sample of
/// the loop is untouched.
const LOOP_FADE: i64 = 240;

/// The song on the unrolled timeline.
pub struct View<'a> {
    pub song: &'a Song,
    pub timeline: Timeline,
    /// Loudness of each stem: the search listens to what is heard.
    pub gains: &'a [f32],
}

impl View<'_> {
    fn read(&self, samples: &[f32], from: i64, out: &mut [f32]) {
        let get = |i: i64| if i < 0 { 0.0 } else { samples.get(i as usize).copied().unwrap_or(0.0) };
        let Some((start, end)) = self.timeline.region else {
            if from >= 0 && from as usize + out.len() <= samples.len() {
                out.copy_from_slice(&samples[from as usize..from as usize + out.len()]);
            } else {
                for (o, i) in out.iter_mut().zip(from..) {
                    *o = get(i);
                }
            }
            return;
        };
        for (o, v) in out.iter_mut().zip(from..) {
            let i = self.timeline.song(v);
            *o = get(i);
            let into = i - (end - LOOP_FADE);
            if into >= 0 && i < end {
                let w = into as f32 / LOOP_FADE as f32;
                *o += w * (get(start - LOOP_FADE + into) - *o);
            }
        }
    }

    fn mono(&self, from: i64, out: &mut [f32], scratch: &mut [f32]) {
        out.fill(0.0);
        let silent = self.gains.iter().all(|g| *g == 0.0);
        for (stem, gain) in self.song.stems.iter().zip(self.gains) {
            let gain = if silent { 1.0 } else { *gain };
            if gain > 0.0 {
                let s = &mut scratch[..out.len()];
                self.read(&stem.mono, from, s);
                for (o, s) in out.iter_mut().zip(s) {
                    *o += gain * *s;
                }
            }
        }
    }
}

pub struct Stretcher {
    start: i64,
    speed: f64,
    /// Virtual sample in the middle of the last grain, and the number of the next grain.
    prev: i64,
    next: i64,
    /// Where the grains come from while scrubbing (speed 0).
    pub scrub: i64,
    window: Vec<f32>,
    /// Second half of the last grain, per stem.
    tails: Vec<[Vec<f32>; 2]>,
    like: Vec<f32>,
    around: Vec<f32>,
    scratch: Vec<f32>,
}

impl Stretcher {
    pub fn new(stems: usize) -> Self {
        Stretcher {
            start: 0,
            speed: 1.0,
            prev: 0,
            next: 1,
            scrub: 0,
            window: (0..2 * HOP).map(|i| 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / HOP as f32).cos()).collect(),
            tails: (0..stems).map(|_| [vec![0.0; HOP], vec![0.0; HOP]]).collect(),
            like: vec![0.0; 2 * HOP],
            around: vec![0.0; 2 * (HOP + REACH as usize)],
            scratch: vec![0.0; 2 * (HOP + REACH as usize)],
        }
    }

    pub fn start(&mut self, view: &View, at: i64, speed: f64) {
        (self.start, self.speed, self.prev, self.next, self.scrub) = (at, speed, at, 1, at);
        self.keep_tail(view, at);
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Output samples made since the start.
    pub fn made(&self) -> i64 {
        (self.next - 1) * H
    }

    /// The output sample (since the start) at which a virtual sample is heard. Everything scheduled uses this.
    pub fn out_of(&self, v: i64) -> i64 {
        ((v - self.start) as f64 / self.speed).round() as i64
    }

    /// The exact song position heard at an output sample since the start.
    pub fn heard(&self, out: i64) -> f64 {
        if self.speed == 0.0 { self.scrub as f64 } else { self.start as f64 + out as f64 * self.speed }
    }

    fn pinned(&self, view: &View, pins: &[i64], grain: i64) -> Option<i64> {
        if self.speed == 0.0 {
            return None;
        }
        let centre = grain * H;
        let target = self.heard(centre) as i64;
        let mut found: Option<(i64, i64)> = None;
        view.timeline.each(pins, |p| *p, target - H - 2, target + H + 2, |v, _| {
            let away = (self.out_of(v) - centre).abs();
            if away < H && found.is_none_or(|(a, _)| away < a) {
                found = Some((away, v + centre - self.out_of(v)));
            }
        });
        found.map(|f| f.1)
    }

    /// How far a grain that covers no pin may go: not across one. Else the onset on the beat would be heard once more,
    /// faintly, just before or after its place.
    fn free(&self, view: &View, pins: &[i64], target: i64) -> (i64, i64) {
        let (mut low, mut high) = (i64::MIN, i64::MAX);
        if self.speed > 0.0 {
            let centre = self.next * H;
            view.timeline.each(pins, |p| *p, target - REACH - 2 * H, target + REACH + 2 * H, |v, _| {
                if self.out_of(v) <= centre - H {
                    low = v + H;
                } else if self.out_of(v) >= centre + H && high == i64::MAX {
                    high = v - H;
                }
            });
        }
        // Two pins closer than a grain: the one ahead counts.
        (low.min(high), high)
    }

    /// The next [`HOP`] samples of every stem.
    pub fn hop(&mut self, view: &View, pins: &[i64], out: &mut [[Vec<f32>; 2]]) {
        if self.speed == 1.0 {
            // Untouched, to the last bit.
            for (stem, out) in view.song.stems.iter().zip(out) {
                for c in 0..2 {
                    view.read(&stem.channels[c], self.start + self.made(), &mut out[c]);
                }
            }
            self.next += 1;
            return;
        }
        let pos = self.pinned(view, pins, self.next).unwrap_or_else(|| {
            let target = self.heard(self.next * H).round() as i64;
            let (low, high) = self.free(view, pins, target);
            let pos = self.search(view, self.prev + H, target, REACH, COARSE, 0.0, low, high);
            let pos = self.search(view, self.prev + H, pos, COARSE as i64 - 1, 1, 0.0, low, high);
            // A pin ahead: the waveform has to arrive there in phase. The difference is spread over several crossfades.
            match (1..=LOOK_AHEAD).find_map(|m| self.pinned(view, pins, self.next + m).map(|p| (m, p - m * H))) {
                Some((m, meets)) => {
                    let there = self.search(view, meets, pos, MAX_LAG, COARSE, 0.2, low, high);
                    let there = self.search(view, meets, there, COARSE as i64 - 1, 1, 0.0, low, high);
                    (pos + (there - pos) / (m + 1)).clamp(low, high)
                }
                None => pos,
            }
        });
        for ((stem, out), tail) in view.song.stems.iter().zip(out).zip(&self.tails) {
            for c in 0..2 {
                view.read(&stem.channels[c], pos - H, &mut out[c]);
                for ((o, w), t) in out[c].iter_mut().zip(&self.window).zip(&tail[c]) {
                    *o = *o * w + t;
                }
            }
        }
        self.keep_tail(view, pos);
        self.prev = pos;
        self.next += 1;
    }

    fn keep_tail(&mut self, view: &View, pos: i64) {
        for (stem, tail) in view.song.stems.iter().zip(&mut self.tails) {
            for c in 0..2 {
                view.read(&stem.channels[c], pos, &mut tail[c]);
                for (t, w) in tail[c].iter_mut().zip(&self.window[HOP..]) {
                    *t *= w;
                }
            }
        }
    }

    /// The centre within ±`reach` of `around` (and from `low` to `high`) whose grain is most like the one at `like`; `bias` prefers short ways.
    #[allow(clippy::too_many_arguments)]
    fn search(&mut self, view: &View, like: i64, around: i64, reach: i64, step: usize, bias: f32, low: i64, high: i64) -> i64 {
        let n = 2 * (HOP + reach as usize);
        view.mono(like - H, &mut self.like, &mut self.scratch);
        view.mono(around - reach - H, &mut self.around[..n], &mut self.scratch);
        let mut best = (0.0, 0);
        let (low, high) = ((low.saturating_sub(around)).max(-reach), (high.saturating_sub(around)).min(reach));
        for lag in (low..=high).step_by(step) {
            let g = &self.around[(lag + reach) as usize..][..2 * HOP];
            let v = dot(g, &self.like) / dot(g, g).max(1e-9).sqrt() * (1.0 - bias * lag.abs() as f32 / reach as f32);
            if v > best.0 {
                best = (v, lag);
            }
        }
        around + best.1.clamp(low.min(high), high)
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut acc = [0f32; 16];
    for (x, y) in a.chunks_exact(16).zip(b.chunks_exact(16)) {
        for i in 0..16 {
            acc[i] += x[i] * y[i];
        }
    }
    acc.iter().sum()
}
