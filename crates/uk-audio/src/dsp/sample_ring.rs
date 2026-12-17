use std::sync::atomic::{
    AtomicI64, AtomicU32, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

/// One writer (the audio callback), any number of readers. Writing never blocks; an overrun drops the oldest samples.
///
/// The samples are relaxed atomics, plain loads and stores on every processor we run on: a reader that races the writer
/// may see newer samples than it asked for, never anything undefined.
pub struct SampleRing {
    samples: Box<[AtomicU32]>,
    /// All samples ever written.
    written: AtomicI64,
    largest_write: AtomicUsize,
}

impl SampleRing {
    pub fn new(capacity: usize) -> Self {
        Self {
            samples: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
            written: AtomicI64::new(0),
            largest_write: AtomicUsize::new(0),
        }
    }

    pub fn capacity(&self) -> usize {
        self.samples.len()
    }

    pub fn total_written(&self) -> i64 {
        self.written.load(Acquire)
    }

    /// The biggest block written so far: how bursty the writer is. A streaming reader must stay this far behind.
    pub fn largest_write(&self) -> usize {
        self.largest_write.load(Relaxed)
    }

    /// The places of `count` samples from absolute index `from` on.
    fn places(&self, from: i64, count: usize) -> impl Iterator<Item = &AtomicU32> {
        let (before, after) = self.samples.split_at(from as usize % self.samples.len());
        after.iter().chain(before).take(count)
    }

    /// The writer's side. At most one ring's worth at a time.
    pub fn write(&self, samples: &[f32]) {
        let written = self.written.load(Relaxed);
        for (place, sample) in self.places(written, samples.len()).zip(samples) {
            place.store(sample.to_bits(), Relaxed);
        }
        self.largest_write.fetch_max(samples.len(), Relaxed);
        self.written.store(written + samples.len() as i64, Release);
    }

    fn copy(&self, from: i64, to: &mut [f32]) {
        let places = self.places(from, to.len());
        for (sample, place) in to.iter_mut().zip(places) {
            *sample = f32::from_bits(place.load(Relaxed));
        }
    }

    /// The most recent samples; false if there are not enough yet.
    pub fn read_latest(&self, to: &mut [f32]) -> bool {
        self.read_until(self.total_written(), to)
    }

    /// The samples before absolute index `end`; false if they are not written yet or not kept any more.
    pub fn read_until(&self, end: i64, to: &mut [f32]) -> bool {
        let (from, written) = (end - to.len() as i64, self.total_written());
        let kept = from >= 0 && end <= written && from >= written - self.samples.len() as i64;
        if kept {
            self.copy(from, to);
        }
        kept
    }

    /// For streaming: from absolute index `from`, or from the oldest sample still kept. Returns how many.
    pub fn read_from(&self, from: i64, to: &mut [f32]) -> usize {
        let written = self.total_written();
        let from = from.max(0).max(written - self.samples.len() as i64);
        let count = (written - from).clamp(0, to.len() as i64) as usize;
        self.copy(from, &mut to[..count]);
        count
    }
}
