/// The last few MIDI notes with median smoothing — rejects one-off spikes and dropouts that a running mean would let
/// through. -1 means "no pitch". Allocates only when created.
#[derive(Debug, Clone)]
pub struct PitchRingBuffer {
    notes: Box<[f64]>,
    sorted: Box<[f64]>,
    next: usize,
    count: usize,
}

const NO_PITCH: f64 = -1.0;

impl PitchRingBuffer {
    pub const DEFAULT_SIZE: usize = 5;

    /// Holds at least one note.
    pub fn new(size: usize) -> Self {
        let empty = vec![NO_PITCH; size.max(1)].into_boxed_slice();
        Self { notes: empty.clone(), sorted: empty, next: 0, count: 0 }
    }

    pub fn size(&self) -> usize {
        self.notes.len()
    }

    pub fn push(&mut self, midi_note: f64) {
        self.notes[self.next] = midi_note;
        self.next = (self.next + 1) % self.notes.len();
        self.count = (self.count + 1).min(self.notes.len());
    }

    /// Median of the valid (≥ 0) notes currently held, or -1 if there are none.
    pub fn median(&mut self) -> f64 {
        let mut n = 0;
        for &note in self.notes[..self.count].iter().filter(|&&note| note >= 0.0) {
            self.sorted[n] = note;
            n += 1;
        }

        let sorted = &mut self.sorted[..n];
        sorted.sort_unstable_by(f64::total_cmp);
        let mid = n / 2;
        match n {
            0 => NO_PITCH,
            _ if n % 2 == 0 => (sorted[mid - 1] + sorted[mid]) / 2.0,
            _ => sorted[mid],
        }
    }

    pub fn reset(&mut self) {
        self.notes.fill(NO_PITCH);
        self.next = 0;
        self.count = 0;
    }
}

impl Default for PitchRingBuffer {
    fn default() -> Self {
        Self::new(Self::DEFAULT_SIZE)
    }
}
