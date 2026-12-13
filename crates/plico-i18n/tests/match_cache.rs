//! This single-test binary starts with an empty process cache.
use plico_i18n::match_locale;
#[path = "../../../tests/support/counted_allocator.rs"]
mod counted_allocator;

use counted_allocator::{Counted, measure_thread};

#[global_allocator]
static ALLOCATOR: Counted<false, true> = Counted;

fn allocations(run: impl FnOnce()) -> usize {
    let (_, calls, _) = measure_thread(run);
    calls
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
