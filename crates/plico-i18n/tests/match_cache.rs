//! This single-test binary starts with an empty process cache.
use plico_i18n::match_locale;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

struct Count;
thread_local! { static ALLOCS: Cell<usize> = const { Cell::new(0) }; }

// SAFETY: all allocation/deallocation is delegated unchanged to the system allocator.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Count = Count;

fn allocations(f: impl FnOnce()) -> usize {
    let before = ALLOCS.get();
    f();
    ALLOCS.get() - before
}

#[test]
fn warmed_results_and_misses_allocate_nothing_and_cache_is_bounded() {
    let p = ["zh-TW", "en-AU"];
    let s = ["en", "zh-Hans", "zh-Hant"];
    assert_eq!(match_locale(&p, &s), Some("zh-Hant"));
    assert_eq!(match_locale(&["ja"], &s), None);
    assert_eq!(
        allocations(|| {
            for _ in 0..100 {
                assert_eq!(match_locale(&p, &s), Some("zh-Hant"));
                assert_eq!(match_locale(&["ja"], &s), None);
            }
        }),
        0
    );
    for i in 0..254 {
        assert_eq!(match_locale(&[&format!("en-x-{i}")], &["en"]), Some("en"));
    }
    let overflow = || assert_eq!(match_locale(&["en-x-extra"], &["en"]), Some("en"));
    overflow();
    assert!(allocations(overflow) > 0);
    assert_eq!(
        allocations(|| assert_eq!(match_locale(&p, &s), Some("zh-Hant"))),
        0
    );
}
