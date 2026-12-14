#![allow(dead_code, reason = "each probe selects one allocation counter")]

use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
};
/// Count allocation requests in a benchmark region without changing which
/// zeroing path the workload uses. GPU probes measure just the caller thread
/// so internal loader and driver work cannot enter their samples.
pub struct Counted<const DIRECT_ZEROED: bool, const THREAD_LOCAL: bool = false>;
static ENABLED: AtomicBool = AtomicBool::new(false);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static THREAD_COUNTS: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}

fn record<const THREAD_LOCAL: bool>(size: usize) {
    if THREAD_LOCAL {
        let _ = THREAD_COUNTS.try_with(|counts| {
            if let Some((calls, bytes)) = counts.get() {
                counts.set(Some((calls + 1, bytes + size)));
            }
        });
    } else if ENABLED.load(Relaxed) {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(size, Relaxed);
    }
}

// SAFETY: every allocation is delegated unchanged to System; atomics only observe it.
unsafe impl<const DIRECT_ZEROED: bool, const THREAD_LOCAL: bool> GlobalAlloc
    for Counted<DIRECT_ZEROED, THREAD_LOCAL>
{
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record::<THREAD_LOCAL>(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        record::<THREAD_LOCAL>(size);
        unsafe { System.realloc(pointer, layout, size) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if !DIRECT_ZEROED {
            let ptr = unsafe { self.alloc(layout) };
            if !ptr.is_null() {
                unsafe { ptr.write_bytes(0, layout.size()) };
            }
            return ptr;
        }
        record::<THREAD_LOCAL>(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
}
pub fn measure<T>(run: impl FnOnce() -> T) -> (T, usize, usize) {
    struct Stop;
    impl Drop for Stop {
        fn drop(&mut self) {
            ENABLED.store(false, Relaxed);
        }
    }

    CALLS.store(0, Relaxed);
    BYTES.store(0, Relaxed);
    ENABLED.store(true, Relaxed);
    let stop = Stop;
    let result = run();
    drop(stop);
    (result, CALLS.load(Relaxed), BYTES.load(Relaxed))
}

pub fn measure_thread<T>(run: impl FnOnce() -> T) -> (T, usize, usize) {
    struct Stop;
    impl Drop for Stop {
        fn drop(&mut self) {
            THREAD_COUNTS.set(None);
        }
    }
    assert!(
        THREAD_COUNTS.get().is_none(),
        "nested thread allocation sample"
    );
    THREAD_COUNTS.set(Some((0, 0)));
    let stop = Stop;
    let result = run();
    let (calls, bytes) = THREAD_COUNTS.get().unwrap();
    drop(stop);
    (result, calls, bytes)
}
