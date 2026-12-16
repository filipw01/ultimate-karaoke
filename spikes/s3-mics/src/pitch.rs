//! Port of `Core/Game/PitchRingBuffer.cs` and the scale of `PitchMatching.cs`.

/// MIDI scale: A4 = 69, C4 = 60 (UltraStar pitch = MIDI − 60).
pub fn hz_to_midi(hz: f64) -> f64 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

/// Median over the last five results; −1 means "no pitch" and is left out of the median.
#[derive(Default)]
pub struct PitchRingBuffer {
    buf: [f64; 5],
    ptr: usize,
    count: usize,
}

impl PitchRingBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, midi: f64) {
        self.buf[self.ptr] = midi;
        self.ptr = (self.ptr + 1) % self.buf.len();
        self.count = (self.count + 1).min(self.buf.len());
    }

    pub fn median(&self) -> f64 {
        let mut s = [0f64; 5];
        let mut n = 0;
        for v in &self.buf[..self.count] {
            if *v >= 0.0 {
                s[n] = *v;
                n += 1;
            }
        }
        if n == 0 {
            return -1.0;
        }
        s[..n].sort_unstable_by(f64::total_cmp);
        if n % 2 == 0 { (s[n / 2 - 1] + s[n / 2]) / 2.0 } else { s[n / 2] }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
