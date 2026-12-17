//! Time stretching with the pitch kept: WSOLA with pinned beats. Grains of 21 ms, half overlapped; each is taken from
//! the place within ±15 ms of the mapped position where it continues the one before best. A grain over a *pin* (a
//! sample something is scheduled on) is taken from exactly the mapped position, so there the output is the song, sample
//! for sample. The stems are in memory, so every position can be read at once: no latency, and no warm-up after a seek.

use std::f32::consts::PI;

use super::Song;
use super::timeline::Timeline;

/// Half a grain: the output is made in pieces of this many samples.
pub const HOP: usize = 512;
const H: i64 = HOP as i64;
/// How far from its place a grain may come. This and the other lengths are tuned in samples for 44.1–48 kHz.
const REACH: i64 = 720;
/// The search looks at every fourth place first, then at those around the best one.
const COARSE: i64 = 4;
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
    /// Each stem's loudness: the search listens to what is heard.
    pub gains: &'a [f32],
}

impl View<'_> {
    fn read(&self, samples: &[f32], from: i64, out: &mut [f32]) {
        let get = |i: i64| usize::try_from(i).ok().and_then(|i| samples.get(i)).copied().unwrap_or(0.0);
        let Some((start, end)) = self.timeline.region else {
            match usize::try_from(from).ok().and_then(|from| samples.get(from..from + out.len())) {
                Some(there) => out.copy_from_slice(there),
                None => out.iter_mut().zip(from..).for_each(|(o, i)| *o = get(i)),
            }
            return;
        };
        for (o, v) in out.iter_mut().zip(from..) {
            let i = self.timeline.song(v);
            *o = get(i);
            let into = i - (end - LOOP_FADE);
            if into >= 0 && i < end {
                let weight = into as f32 / LOOP_FADE as f32;
                *o += weight * (get(start - LOOP_FADE + into) - *o);
            }
        }
    }

    /// What is heard, in mono.
    fn mono(&self, from: i64, out: &mut [f32], scratch: &mut [f32]) {
        out.fill(0.0);
        let scratch = &mut scratch[..out.len()];
        let silent = self.gains.iter().all(|g| *g == 0.0);
        for (stem, gain) in self.song.stems.iter().zip(self.gains) {
            let gain = if silent { 1.0 } else { *gain };
            if gain > 0.0 {
                self.read(&stem.mono, from, scratch);
                out.iter_mut().zip(&*scratch).for_each(|(o, s)| *o += gain * s);
            }
        }
    }
}

pub struct Stretcher {
    start: i64,
    speed: f64,
    /// Virtual sample in the middle of the last grain, and the number of the next grain.
    previous: i64,
    next: i64,
    /// Where the grains come from while the sound is held (speed 0).
    pub held_at: i64,
    window: Vec<f32>,
    /// The second half of the last grain, per stem.
    tails: Vec<[Vec<f32>; 2]>,
    like: Vec<f32>,
    around: Vec<f32>,
    scratch: Vec<f32>,
}

/// Looks for the grain most like the one at `like`.
struct Search {
    like: i64,
    around: i64,
    reach: i64,
    step: i64,
    /// Prefers short ways, 0–1.
    bias: f32,
    /// Centres a grain may have.
    bounds: (i64, i64),
}

impl Stretcher {
    pub fn new(stems: usize) -> Self {
        Self {
            start: 0,
            speed: 1.0,
            previous: 0,
            next: 1,
            held_at: 0,
            window: (0..2 * HOP).map(|i| 0.5 - 0.5 * (PI * i as f32 / HOP as f32).cos()).collect(),
            tails: (0..stems).map(|_| [vec![0.0; HOP], vec![0.0; HOP]]).collect(),
            like: vec![0.0; 2 * HOP],
            around: vec![0.0; 2 * (HOP + REACH as usize)],
            scratch: vec![0.0; 2 * (HOP + REACH as usize)],
        }
    }

    pub fn start(&mut self, view: &View, at: i64, speed: f64) {
        (self.start, self.speed, self.previous, self.next, self.held_at) = (at, speed, at, 1, at);
        self.keep_tail(view, at);
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Output samples made since the start.
    pub fn made(&self) -> i64 {
        (self.next - 1) * H
    }

    /// The output sample since the start at which a virtual sample is heard. Everything scheduled uses this.
    pub fn output_of(&self, virtual_sample: i64) -> i64 {
        ((virtual_sample - self.start) as f64 / self.speed).round() as i64
    }

    /// The exact virtual position heard at an output sample since the start.
    pub fn heard_at(&self, output: i64) -> f64 {
        if self.speed == 0.0 { self.held_at as f64 } else { self.start as f64 + output as f64 * self.speed }
    }

    /// Where a grain has to be taken from if it covers a pin; the pin nearest to its middle counts.
    fn pinned(&self, view: &View, pins: &[i64], grain: i64) -> Option<i64> {
        if self.speed == 0.0 {
            return None;
        }
        let centre = grain * H;
        let target = self.heard_at(centre) as i64;
        let mut nearest: Option<(i64, i64)> = None;
        view.timeline.each(
            pins,
            |p| *p,
            target - H - 2,
            target + H + 2,
            |v, _| {
                let distance = (self.output_of(v) - centre).abs();
                if distance < H && nearest.is_none_or(|(d, _)| distance < d) {
                    nearest = Some((distance, v + centre - self.output_of(v)));
                }
            },
        );
        nearest.map(|(_, position)| position)
    }

    /// How far a grain that covers no pin may go: not across one. Otherwise the onset on the beat would be heard a
    /// second time, faintly, just before or after its place.
    fn bounds(&self, view: &View, pins: &[i64], target: i64) -> (i64, i64) {
        let (mut low, mut high) = (i64::MIN, i64::MAX);
        if self.speed > 0.0 {
            let centre = self.next * H;
            view.timeline.each(
                pins,
                |p| *p,
                target - REACH - 2 * H,
                target + REACH + 2 * H,
                |v, _| {
                    if self.output_of(v) <= centre - H {
                        low = v + H;
                    } else if self.output_of(v) >= centre + H && high == i64::MAX {
                        high = v - H;
                    }
                },
            );
        }
        // Two pins closer than a grain: the one ahead counts.
        (low.min(high), high)
    }

    /// The next [`HOP`] samples of every stem.
    pub fn hop(&mut self, view: &View, pins: &[i64], out: &mut [[Vec<f32>; 2]]) {
        if self.speed == 1.0 {
            // Untouched, to the last bit.
            for (stem, out) in view.song.stems.iter().zip(out) {
                for (samples, out) in stem.channels.iter().zip(out) {
                    view.read(samples, self.start + self.made(), out);
                }
            }
            self.next += 1;
            return;
        }

        let position = self.pinned(view, pins, self.next).unwrap_or_else(|| self.best_position(view, pins));
        for ((stem, out), tail) in view.song.stems.iter().zip(out).zip(&self.tails) {
            for ((samples, out), tail) in stem.channels.iter().zip(out).zip(tail) {
                view.read(samples, position - H, out);
                out.iter_mut().zip(&self.window).zip(tail).for_each(|((o, w), t)| *o = *o * w + t);
            }
        }
        self.keep_tail(view, position);
        self.previous = position;
        self.next += 1;
    }

    fn best_position(&mut self, view: &View, pins: &[i64]) -> i64 {
        let target = self.heard_at(self.next * H).round() as i64;
        let bounds = self.bounds(view, pins, target);
        let like = self.previous + H;
        let position = self.search(view, &Search { like, around: target, reach: REACH, step: COARSE, bias: 0.0, bounds });
        let position = self.search(view, &Search { like, around: position, reach: COARSE - 1, step: 1, bias: 0.0, bounds });

        // A pin ahead: the waveform has to arrive there in phase. The difference is spread over several grains.
        let ahead = (1..=LOOK_AHEAD).find_map(|n| self.pinned(view, pins, self.next + n).map(|p| (n, p - n * H)));
        let Some((grains, like)) = ahead else { return position };
        let there = self.search(view, &Search { like, around: position, reach: MAX_LAG, step: COARSE, bias: 0.2, bounds });
        let there = self.search(view, &Search { like, around: there, reach: COARSE - 1, step: 1, bias: 0.0, bounds });
        (position + (there - position) / (grains + 1)).clamp(bounds.0, bounds.1)
    }

    fn keep_tail(&mut self, view: &View, position: i64) {
        for (stem, tail) in view.song.stems.iter().zip(&mut self.tails) {
            for (samples, tail) in stem.channels.iter().zip(tail) {
                view.read(samples, position, tail);
                tail.iter_mut().zip(&self.window[HOP..]).for_each(|(t, w)| *t *= w);
            }
        }
    }

    /// The best centre.
    fn search(&mut self, view: &View, s: &Search) -> i64 {
        let length = 2 * (HOP + s.reach as usize);
        view.mono(s.like - H, &mut self.like, &mut self.scratch);
        view.mono(s.around - s.reach - H, &mut self.around[..length], &mut self.scratch);
        let low = s.bounds.0.saturating_sub(s.around).max(-s.reach);
        let high = s.bounds.1.saturating_sub(s.around).min(s.reach);
        let mut best = (0.0, 0);
        for lag in (low..=high).step_by(s.step as usize) {
            let grain = &self.around[(lag + s.reach) as usize..][..2 * HOP];
            let nearness = 1.0 - s.bias * lag.abs() as f32 / s.reach as f32;
            let likeness = dot(grain, &self.like) / dot(grain, grain).max(1e-9).sqrt() * nearness;
            if likeness > best.0 {
                best = (likeness, lag);
            }
        }
        s.around + best.1.clamp(low.min(high), high)
    }
}

/// In sixteen sums, which the compiler turns into vector instructions.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut sums = [0f32; 16];
    for (a, b) in a.as_chunks::<16>().0.iter().zip(b.as_chunks::<16>().0) {
        for ((sum, a), b) in sums.iter_mut().zip(a).zip(b) {
            *sum += a * b;
        }
    }
    sums.iter().sum()
}
