//! One decode, many windows: mpv draws into a slot of a shared-memory pool, every window reads the same slot.
//! A slot is reused only when the last `Arc<Frame>` to it is gone, so nothing is copied on the way to a window.
#![allow(dead_code)]

use std::os::fd::{AsFd, BorrowedFd, FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex};

pub const MAX_W: usize = 1280;
pub const MAX_H: usize = 720;
/// Page aligned (900 pages), so a slot can be its own mapping if a platform wants that.
pub const SLOT_BYTES: usize = MAX_W * MAX_H * 4;
pub const SLOTS: usize = 8;
/// One more page after the slots: a single nearly black pixel, the backdrop under the video.
pub const BACKDROP_OFFSET: usize = SLOT_BYTES * SLOTS;
pub const POOL_BYTES: usize = BACKDROP_OFFSET + 4096;

pub fn now_ns() -> u64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

pub struct FramePool {
    fd: OwnedFd,
    base: *mut u8,
    busy: [AtomicBool; SLOTS],
    seq: AtomicU64,
    /// No free slot when mpv had a frame: a window holds frames for too long.
    pub starved: AtomicU64,
}
unsafe impl Send for FramePool {}
unsafe impl Sync for FramePool {}

impl FramePool {
    pub fn new() -> Arc<Self> {
        unsafe {
            let fd = libc::memfd_create(c"uk-frames".as_ptr(), libc::MFD_CLOEXEC);
            assert!(fd >= 0, "memfd_create");
            let len = POOL_BYTES;
            assert_eq!(libc::ftruncate(fd, len as i64), 0);
            let base = libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0);
            assert!(base != libc::MAP_FAILED, "mmap");
            // (1, 1, 1), so a test can tell it from the desktop behind the window.
            base.cast::<u8>().add(BACKDROP_OFFSET).cast::<u32>().write(0x0001_0101);
            Arc::new(Self {
                fd: OwnedFd::from_raw_fd(fd),
                base: base.cast(),
                busy: Default::default(),
                seq: AtomicU64::new(0),
                starved: AtomicU64::new(0),
            })
        }
    }

    pub fn fd(&self) -> BorrowedFd<'_> {
        self.fd.as_fd()
    }

    /// A free slot to draw into. The frame is nobody else's until it is published in an `Arc`.
    pub fn acquire(self: &Arc<Self>, w: usize, h: usize) -> Option<Frame> {
        debug_assert!(w <= MAX_W && h <= MAX_H);
        let slot = (0..SLOTS).find(|&i| self.busy[i].compare_exchange(false, true, Acquire, Relaxed).is_ok());
        let Some(slot) = slot else {
            self.starved.fetch_add(1, Relaxed);
            return None;
        };
        Some(Frame { pool: self.clone(), slot, w, h, stride: (w * 4).next_multiple_of(64).min(MAX_W * 4), seq: 0, published_ns: 0 })
    }
}

impl Drop for FramePool {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.base.cast(), POOL_BYTES) };
    }
}

/// BGR0, top-down.
pub struct Frame {
    pool: Arc<FramePool>,
    pub slot: usize,
    pub w: usize,
    pub h: usize,
    pub stride: usize,
    pub seq: u64,
    pub published_ns: u64,
}

impl Frame {
    pub fn ptr(&self) -> *mut u8 {
        unsafe { self.pool.base.add(self.slot * SLOT_BYTES) }
    }
    pub fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr(), self.stride * self.h) }
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        self.pool.busy[self.slot].store(false, Release);
    }
}

type Subscriber = Box<dyn Fn(&Arc<Frame>) + Send>;

/// DJ's `FrameBus`: the newest frame, and everyone who wants to know about it.
pub struct FrameBus {
    pub pool: Arc<FramePool>,
    latest: Mutex<Option<Arc<Frame>>>,
    subs: Mutex<Vec<Subscriber>>,
    pub published: AtomicU64,
    /// When each frame was published, for the report.
    pub times: Mutex<Vec<u64>>,
}

impl FrameBus {
    pub fn new() -> Arc<Self> {
        Arc::new(Self { pool: FramePool::new(), latest: Mutex::new(None), subs: Mutex::new(vec![]), published: AtomicU64::new(0), times: Mutex::new(Vec::with_capacity(1 << 16)) })
    }
    pub fn publish(&self, mut f: Frame) {
        f.seq = self.pool.seq.fetch_add(1, Relaxed) + 1;
        f.published_ns = now_ns();
        let f = Arc::new(f);
        *self.latest.lock().unwrap() = Some(f.clone());
        self.times.lock().unwrap().push(f.published_ns);
        self.published.fetch_add(1, Relaxed);
        for s in self.subs.lock().unwrap().iter() {
            s(&f);
        }
    }
    pub fn latest(&self) -> Option<Arc<Frame>> {
        self.latest.lock().unwrap().clone()
    }
    /// Called on mpv's render thread: hand over the `Arc` and return.
    pub fn subscribe(&self, f: impl Fn(&Arc<Frame>) + Send + 'static) {
        self.subs.lock().unwrap().push(Box::new(f));
    }
    pub fn clear(&self) {
        self.subs.lock().unwrap().clear();
        *self.latest.lock().unwrap() = None;
    }
}
