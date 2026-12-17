//! Proof for "nothing in an audio callback allocates". Every callback runs inside [`realtime`]; a program or test that
//! installs [`CountingAllocator`] counts what is allocated and freed in there:
//!
//! ```
//! #[global_allocator]
//! static ALLOCATOR: uk_audio::realtime::CountingAllocator = uk_audio::realtime::CountingAllocator;
//! ```

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static TOTAL: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static IN_CALLBACK: Cell<bool> = const { Cell::new(false) };
    static HERE: Cell<u64> = const { Cell::new(0) };
}

/// The system's allocator, plus the count.
pub struct CountingAllocator;

fn count() {
    if IN_CALLBACK.get() {
        TOTAL.fetch_add(1, Relaxed);
        HERE.set(HERE.get() + 1);
    }
}

// SAFETY: every call goes to the system's allocator unchanged; counting touches only atomics and const thread-locals,
// which neither allocate nor have destructors.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count();
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

/// Runs the body of an audio callback.
pub fn realtime<R>(body: impl FnOnce() -> R) -> R {
    IN_CALLBACK.set(true);
    let result = body();
    IN_CALLBACK.set(false);
    result
}

/// Allocations and frees in all callbacks of all threads so far. 0 without the [`CountingAllocator`].
pub fn allocations() -> u64 {
    TOTAL.load(Relaxed)
}

/// Allocations and frees `body` makes on this thread.
pub fn allocations_in(body: impl FnOnce()) -> u64 {
    let before = HERE.get();
    realtime(body);
    HERE.get() - before
}
