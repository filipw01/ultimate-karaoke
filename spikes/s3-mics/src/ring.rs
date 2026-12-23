//! The samples on their way from the callback to the analysis.
use std::sync::atomic::{AtomicU32, AtomicUsize, AtomicI64, Ordering::{Acquire, Relaxed, Release}};

/// Single-producer ring; any thread may read. `write` never blocks, an overrun drops the oldest samples.
/// The samples are relaxed atomics (plain loads and stores on x86 and ARM), so a reader racing the writer is defined.
pub struct SampleRing {
    buf: Box<[AtomicU32]>,
    written: AtomicI64,
    largest_write: AtomicUsize,
}

impl SampleRing {
    pub fn new(capacity: usize) -> Self {
        SampleRing { buf: (0..capacity).map(|_| AtomicU32::new(0)).collect(), written: AtomicI64::new(0), largest_write: AtomicUsize::new(0) }
    }

    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    pub fn total_written(&self) -> i64 {
        self.written.load(Acquire)
    }

    /// The biggest block written so far: how bursty the producer is.
    pub fn largest_write(&self) -> usize {
        self.largest_write.load(Relaxed)
    }

    /// Audio thread.
    pub fn write(&self, samples: &[f32]) {
        let w = self.written.load(Relaxed);
        let first = (w as usize) % self.buf.len();
        let mut pos = first;
        for s in samples {
            self.buf[pos].store(s.to_bits(), Relaxed);
            pos += 1;
            if pos == self.buf.len() {
                pos = 0;
            }
        }
        if samples.len() > self.largest_write.load(Relaxed) {
            self.largest_write.store(samples.len(), Relaxed);
        }
        self.written.store(w + samples.len() as i64, Release);
    }

    fn copy(&self, from: i64, dst: &mut [f32]) {
        let mut pos = (from as usize) % self.buf.len();
        for d in dst {
            *d = f32::from_bits(self.buf[pos].load(Relaxed));
            pos += 1;
            if pos == self.buf.len() {
                pos = 0;
            }
        }
    }

    /// The most recent `dst.len()` samples; false if there are not enough yet.
    pub fn read_latest(&self, dst: &mut [f32]) -> bool {
        let w = self.total_written();
        if dst.len() > self.buf.len() || w < dst.len() as i64 {
            return false;
        }
        self.copy(w - dst.len() as i64, dst);
        true
    }

    /// Streaming read from absolute index `from`; skips to the oldest retained sample when behind. Returns the count.
    pub fn read_from(&self, from: i64, dst: &mut [f32]) -> usize {
        let w = self.total_written();
        let from = from.max(0).max(w - self.buf.len() as i64);
        let n = (w - from).clamp(0, dst.len() as i64) as usize;
        self.copy(from, &mut dst[..n]);
        n
    }
}
