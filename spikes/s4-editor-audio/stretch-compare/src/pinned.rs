//! Our own WSOLA: 21 ms grains, half overlapped, each taken from where it continues the previous one best — except
//! around a *pin* (a beat with a note or a click on it), where the grains are taken from exactly the mapped position.
//! There the output is the source, sample for sample. Works because the stems are in memory: any position can be read.
pub const HOP: usize = 512;
const REACH: i64 = 720;
const COARSE: usize = 4;
/// Grains before a pin that share the phase difference.
const LOOK_AHEAD: i64 = 5;
/// Half a period of the lowest voice (60 Hz).
const MAX_LAG: i64 = 400;

pub struct Pinned<'a> {
    /// Stereo frames.
    src: [&'a [f32]; 2],
    mono: &'a [f32],
    /// Source samples with something scheduled on them, ascending.
    pins: &'a [i64],
    start: i64,
    speed: f64,
    /// Source position of the centre of the previous grain, and the number of the next one.
    prev: i64,
    next: i64,
    window: Vec<f32>,
    tail: [Vec<f32>; 2],
}

impl<'a> Pinned<'a> {
    pub fn new(src: [&'a [f32]; 2], mono: &'a [f32], pins: &'a [i64], start: i64, speed: f64) -> Self {
        let window = (0..2 * HOP).map(|i| 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / HOP as f32).cos()).collect();
        let mut p = Pinned { src, mono, pins, start, speed, prev: start, next: 1, window, tail: [vec![0.0; HOP], vec![0.0; HOP]] };
        // Grain 0 is centred on the start: only its second half is heard.
        for c in 0..2 {
            for i in 0..HOP {
                p.tail[c][i] = at(p.src[c], start + i as i64) * p.window[HOP + i];
            }
        }
        p
    }

    /// Output sample (from the start) a source sample is heard at.
    pub fn out_of(&self, source: i64) -> i64 {
        ((source - self.start) as f64 / self.speed).round() as i64
    }

    fn pinned(&self, grain: i64) -> Option<i64> {
        let centre = grain * HOP as i64;
        let target = self.start + (centre as f64 * self.speed) as i64;
        let i = self.pins.partition_point(|p| *p < target - HOP as i64 * 2);
        self.pins[i..].iter().take_while(|p| **p < target + HOP as i64 * 2).map(|p| (*p, self.out_of(*p))).filter(|(_, o)| *o > centre - HOP as i64 && *o < centre + HOP as i64).min_by_key(|(_, o)| (o - centre).abs()).map(|(p, o)| p + centre - o)
    }

    /// The next [`HOP`] output frames.
    pub fn hop(&mut self, out: [&mut [f32]; 2]) {
        let h = HOP as i64;
        let target = self.start + ((self.next * h) as f64 * self.speed).round() as i64;
        let pos = self.pinned(self.next).unwrap_or_else(|| {
            let pos = best(self.mono, self.prev + h, target);
            // A pin ahead: the waveform has to arrive there in phase. Shift it a little in each grain before, so the
            // difference is spread over several crossfades instead of one audible seam.
            match (1..=LOOK_AHEAD).find_map(|m| self.pinned(self.next + m).map(|p| (m, p - m * h))) {
                Some((m, meets)) => pos + phase_lag(self.mono, pos, meets) / (m + 1),
                None => pos,
            }
        });
        for (c, out) in out.into_iter().enumerate() {
            for i in 0..HOP {
                out[i] = self.tail[c][i] + at(self.src[c], pos - h + i as i64) * self.window[i];
                self.tail[c][i] = at(self.src[c], pos + i as i64) * self.window[HOP + i];
            }
        }
        self.prev = pos;
        self.next += 1;
    }
}

fn at(s: &[f32], i: i64) -> f32 {
    if i < 0 { 0.0 } else { s.get(i as usize).copied().unwrap_or(0.0) }
}

/// Where within ±REACH of `target` the waveform continues the one at `from` best.
fn best(s: &[f32], from: i64, target: i64) -> i64 {
    let coarse = search(s, from, target, REACH, COARSE, 0.0);
    search(s, from, coarse, COARSE as i64 - 1, 1, 0.0)
}

/// How far the waveform at `at` has to move to look like the one at `goal`; small moves are preferred.
fn phase_lag(s: &[f32], at: i64, goal: i64) -> i64 {
    let coarse = search(s, goal, at, MAX_LAG, COARSE, 0.2);
    search(s, goal, coarse, COARSE as i64 - 1, 1, 0.0) - at
}

/// The centre within ±`reach` of `around` whose grain correlates best with the grain at `like`.
fn search(s: &[f32], like: i64, around: i64, reach: i64, step: usize, bias: f32) -> i64 {
    let h = HOP as i64;
    if like.min(around - reach) < h || like.max(around + reach) + h >= s.len() as i64 {
        return around;
    }
    let grain = |c: i64| &s[(c - h) as usize..(c + h) as usize];
    let r = grain(like);
    let mut best = (f32::MIN, around);
    for c in (around - reach..=around + reach).step_by(step) {
        let g = grain(c);
        let v = dot(g, r) / dot(g, g).max(1e-9).sqrt() * (1.0 - bias * (c - around).abs() as f32 / reach as f32);
        if v > best.0 {
            best = (v, c);
        }
    }
    best.1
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
