//! Proof for "nothing in an audio callback allocates": a global allocator that counts what happens inside
//! [`realtime`]. A binary or test installs it with `#[global_allocator]`.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub struct RtAlloc;

static VIOLATIONS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static IN_CALLBACK: Cell<bool> = const { Cell::new(false) };
    static LOCAL: Cell<u64> = const { Cell::new(0) };
}

fn note() {
    if IN_CALLBACK.with(Cell::get) {
        VIOLATIONS.fetch_add(1, Relaxed);
        LOCAL.with(|c| c.set(c.get() + 1));
    }
}

unsafe impl GlobalAlloc for RtAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        note();
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        note();
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        note();
        unsafe { System.realloc(p, l, n) }
    }
}

/// Runs an audio callback body; allocations and frees inside are counted (when [`RtAlloc`] is installed).
pub fn realtime<R>(f: impl FnOnce() -> R) -> R {
    IN_CALLBACK.with(|c| c.set(true));
    let r = f();
    IN_CALLBACK.with(|c| c.set(false));
    r
}

/// Allocations and frees inside any callback so far, all threads.
pub fn violations() -> u64 {
    VIOLATIONS.load(Relaxed)
}

/// Allocations and frees `f` makes on this thread.
pub fn count(f: impl FnOnce()) -> u64 {
    let before = LOCAL.with(Cell::get);
    realtime(f);
    LOCAL.with(Cell::get) - before
}
