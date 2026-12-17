//! mpv draws into a slot of a pool, the layer reads the same slot, and the slot is free again when the last `Arc<Frame>`
//! is gone: nothing is copied on the way to the screen.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use crate::lock;

/// The largest picture: enough for projectors, and four times less to move than 1440p.
pub const MAX_WIDTH: usize = 1280;
pub const MAX_HEIGHT: usize = 720;
const SLOT_BYTES: usize = MAX_WIDTH * MAX_HEIGHT * 4;
/// The compositor reads up to two, one is being drawn and one is the newest. While a window is hidden or resized two more
/// are let go late; with five slots single frames were lost then.
const SLOTS: usize = 6;

/// The size to draw a video at: never larger than 1280×720 or than the video, even, in its proportions.
pub fn target_size(video: Option<(usize, usize)>) -> (usize, usize) {
    let (w, h) = video.filter(|&(w, h)| w > 0 && h > 0).unwrap_or((MAX_WIDTH, MAX_HEIGHT));
    let scale = (MAX_WIDTH as f64 / w as f64).min(MAX_HEIGHT as f64 / h as f64).min(1.0);
    let even = |v: usize| (((v as f64 * scale) as usize) & !1).max(2);
    (even(w), even(h))
}

/// The memory of all frames, in one shared file on Linux so that the compositor can read it without a copy.
struct FramePool {
    memory: Memory,
    busy: [AtomicBool; SLOTS],
    start: Instant,
}

impl FramePool {
    fn acquire(self: &Arc<Self>, width: usize, height: usize) -> Option<Frame> {
        assert!(width <= MAX_WIDTH && height <= MAX_HEIGHT);
        let slot =
            self.busy.iter().position(|busy| busy.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).is_ok())?;
        // mpv wants rows at multiples of 64 bytes to draw fast.
        let stride = (width * 4).next_multiple_of(64);
        Some(Frame { pool: self.clone(), slot, width, height, stride, seq: 0, published_ns: 0 })
    }
}

/// One picture: 32 bits a pixel, blue first, the fourth byte unused, top row first.
pub struct Frame {
    pool: Arc<FramePool>,
    slot: usize,
    pub width: usize,
    pub height: usize,
    /// Bytes from one row to the next.
    pub stride: usize,
    /// Goes up by one with every frame of the bus.
    pub seq: u64,
    /// When it was published, on the clock of [`FrameBus::now_ns`].
    pub published_ns: u64,
}

impl Frame {
    pub fn bytes(&self) -> &[u8] {
        // SAFETY: the slot is inside the pool's memory, and nobody writes to it once the frame is shared.
        unsafe { std::slice::from_raw_parts(self.pool.memory.base().add(self.offset()), self.stride * self.height) }
    }

    pub(crate) fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: as above, and `&mut` proves the frame has not been published.
        unsafe { std::slice::from_raw_parts_mut(self.pool.memory.base().add(self.offset()), self.stride * self.height) }
    }

    /// Where the picture starts inside [`Frame::shared_memory`].
    pub fn offset(&self) -> usize {
        self.slot * SLOT_BYTES
    }

    /// The file all frames of the bus lie in, and its size.
    #[cfg(target_os = "linux")]
    pub fn shared_memory(&self) -> (std::os::fd::BorrowedFd<'_>, usize) {
        (self.pool.memory.file(), SLOT_BYTES * SLOTS)
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        self.pool.busy[self.slot].store(false, Ordering::Release);
    }
}

/// What a subscriber of a [`FrameBus`] is told.
pub enum FrameEvent {
    Frame(Arc<Frame>),
    /// Another song, or none: the old picture must go.
    SourceChanged,
}

type Subscriber = Arc<dyn Fn(&FrameEvent) + Send + Sync>;

/// Brings the frames of one source (the player that shows the song's video) to the places that show it. The source
/// changes with every song; subscribers stay.
#[derive(Clone)]
pub struct FrameBus(Arc<Bus>);

struct Bus {
    pool: Arc<FramePool>,
    state: Mutex<BusState>,
    last_source: AtomicU64,
    published: AtomicU64,
}

#[derive(Default)]
struct BusState {
    source: Option<u64>,
    latest: Option<Arc<Frame>>,
    subscribers: Vec<(u64, Subscriber)>,
    last_subscriber: u64,
}

impl Default for FrameBus {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameBus {
    pub fn new() -> Self {
        let pool = FramePool { memory: Memory::new(SLOT_BYTES * SLOTS), busy: Default::default(), start: Instant::now() };
        Self(Arc::new(Bus {
            pool: Arc::new(pool),
            state: Mutex::default(),
            last_source: AtomicU64::new(0),
            published: AtomicU64::new(0),
        }))
    }

    /// An entrance for one player. What it publishes goes nowhere until it is the bus's source.
    pub fn new_source(&self) -> FrameSource {
        FrameSource { bus: self.clone(), id: self.0.last_source.fetch_add(1, Ordering::Relaxed) + 1 }
    }

    /// Only frames of this source pass from now on. Subscribers hear [`FrameEvent::SourceChanged`].
    pub fn set_source(&self, source: Option<&FrameSource>) {
        let id = source.map(|s| s.id);
        let mut state = lock(&self.0.state);
        if state.source == id {
            return;
        }
        state.source = id;
        state.latest = None;
        let subscribers = state.subscribers.clone();
        drop(state);
        for (_, subscriber) in subscribers {
            subscriber(&FrameEvent::SourceChanged);
        }
    }

    pub fn has_source(&self) -> bool {
        lock(&self.0.state).source.is_some()
    }

    /// The newest frame, for a place that joins while the song is paused.
    pub fn latest(&self) -> Option<Arc<Frame>> {
        lock(&self.0.state).latest.clone()
    }

    /// `f` runs on the player's drawing thread: hand the `Arc` on and return. Ends when the subscription is dropped.
    #[must_use = "dropping the subscription ends it"]
    pub fn subscribe(&self, f: impl Fn(&FrameEvent) + Send + Sync + 'static) -> Subscription {
        let mut state = lock(&self.0.state);
        state.last_subscriber += 1;
        let id = state.last_subscriber;
        state.subscribers.push((id, Arc::new(f)));
        Subscription { bus: Arc::downgrade(&self.0), id }
    }

    /// Frames that went out so far.
    pub fn published(&self) -> u64 {
        self.0.published.load(Ordering::Relaxed)
    }

    /// Nanoseconds since the bus was made, the clock of [`Frame::published_ns`].
    pub fn now_ns(&self) -> u64 {
        self.0.pool.start.elapsed().as_nanos() as u64
    }
}

/// Ends with its last reference; a call that is just running may still finish after that.
pub struct Subscription {
    bus: Weak<Bus>,
    id: u64,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(bus) = self.bus.upgrade() {
            lock(&bus.state).subscribers.retain(|(id, _)| *id != self.id);
        }
    }
}

/// Where a player puts its frames.
#[derive(Clone)]
pub struct FrameSource {
    bus: FrameBus,
    id: u64,
}

impl FrameSource {
    /// A free frame to draw into, or `None` while every slot is still being shown.
    pub fn acquire(&self, width: usize, height: usize) -> Option<Frame> {
        self.bus.0.pool.acquire(width, height)
    }

    pub fn publish(&self, mut frame: Frame) {
        let mut state = lock(&self.bus.0.state);
        if state.source != Some(self.id) {
            return;
        }
        frame.seq = self.bus.0.published.fetch_add(1, Ordering::Relaxed) + 1;
        frame.published_ns = self.bus.now_ns();
        let frame = Arc::new(frame);
        state.latest = Some(frame.clone());
        let subscribers = state.subscribers.clone();
        drop(state);
        let event = FrameEvent::Frame(frame);
        for (_, subscriber) in subscribers {
            subscriber(&event);
        }
    }
}

#[cfg(target_os = "linux")]
use shared::Memory;

#[cfg(target_os = "linux")]
mod shared {
    use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};

    pub struct Memory {
        file: OwnedFd,
        base: *mut u8,
        len: usize,
    }

    // SAFETY: plain memory; who may read and write it is the pool's business.
    unsafe impl Send for Memory {}
    unsafe impl Sync for Memory {}

    impl Memory {
        pub fn new(len: usize) -> Self {
            // SAFETY: a new anonymous file, sized and mapped once; every result is checked.
            unsafe {
                let fd = libc::memfd_create(c"uk-frames".as_ptr(), libc::MFD_CLOEXEC);
                assert!(fd >= 0, "memfd_create: {}", std::io::Error::last_os_error());
                let file = OwnedFd::from_raw_fd(fd);
                assert_eq!(libc::ftruncate(fd, len as i64), 0, "ftruncate: {}", std::io::Error::last_os_error());
                let (access, shared) = (libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED);
                let base = libc::mmap(std::ptr::null_mut(), len, access, shared, file.as_raw_fd(), 0);
                assert!(base != libc::MAP_FAILED, "mmap: {}", std::io::Error::last_os_error());
                Self { file, base: base.cast(), len }
            }
        }

        pub fn base(&self) -> *mut u8 {
            self.base
        }

        pub fn file(&self) -> BorrowedFd<'_> {
            self.file.as_fd()
        }
    }

    impl Drop for Memory {
        fn drop(&mut self) {
            // SAFETY: mapped in `new`, and no frame is left when the pool goes.
            unsafe { libc::munmap(self.base.cast(), self.len) };
        }
    }
}

#[cfg(not(target_os = "linux"))]
use heap::Memory;

#[cfg(not(target_os = "linux"))]
mod heap {
    use std::alloc::{Layout, alloc_zeroed, dealloc, handle_alloc_error};

    pub struct Memory {
        base: *mut u8,
        layout: Layout,
    }

    // SAFETY: plain memory; who may read and write it is the pool's business.
    unsafe impl Send for Memory {}
    unsafe impl Sync for Memory {}

    impl Memory {
        pub fn new(len: usize) -> Self {
            let layout = Layout::from_size_align(len, 4096).expect("a valid size");
            // SAFETY: the size is not zero, and the result is checked.
            let base = unsafe { alloc_zeroed(layout) };
            if base.is_null() {
                handle_alloc_error(layout);
            }
            Self { base, layout }
        }

        pub fn base(&self) -> *mut u8 {
            self.base
        }
    }

    impl Drop for Memory {
        fn drop(&mut self) {
            // SAFETY: allocated in `new` with this layout.
            unsafe { dealloc(self.base, self.layout) };
        }
    }
}
