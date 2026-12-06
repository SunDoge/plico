use super::*;

fn scan(scrollbars: &Scrollbars, now: Duration) -> (bool, Option<Duration>) {
    let mut active = scrollbars.dirty
        || !scrollbars.revealed.is_empty()
        || !scrollbars.pointer_changes.is_empty();
    let mut next = None;
    for state in scrollbars.states.values() {
        if state.pinned || state.opacity <= 0. {
            continue;
        }
        if let Some(since) = state.since {
            active |= now.saturating_sub(since) >= IDLE;
            if let Some(deadline) = since.checked_add(IDLE)
                && deadline > now
                && next.is_none_or(|old| deadline < old)
            {
                next = Some(deadline);
            }
        }
    }
    (active, next)
}

fn indexed(scrollbars: &Scrollbars, now: Duration) -> (bool, Option<Duration>) {
    (scrollbars.needs_frame(now), scrollbars.wake_deadline(now))
}

fn metrics() -> ScrollMetrics {
    ScrollMetrics {
        scrollable: [false, true],
        range: [0., 100.],
        ..Default::default()
    }
}

#[test]
fn fade_schedule_matches_full_scan_through_updates_and_removals() {
    let mut bars = Scrollbars::default();
    let ms = Duration::from_millis;
    let [a, b, c, d] = [1_u64, 2, 3, 4].map(NodeId::from);
    for (id, since) in [(a, 0), (b, 0), (c, 100), (d, 200)] {
        bars.sample(id, ms(since), metrics(), (true, false), false);
    }
    let compare = |bars: &Scrollbars| {
        for t in [0, 799, 800, 899, 900, 999, 1000, 1100, 1500, 2000] {
            assert_eq!(indexed(bars, ms(t)), scan(bars, ms(t)), "at {t} ms");
        }
    };
    compare(&bars);
    bars.remove(a);
    assert_eq!(bars.wake_deadline(ms(0)), Some(ms(800)));
    compare(&bars);
    bars.reveal(b, ms(150));
    assert_eq!(bars.wake_deadline(ms(0)), Some(ms(900)));
    assert!(bars.needs_frame(ms(150)));
    compare(&bars);
    bars.sample(b, ms(150), metrics(), (true, false), false);
    bars.finish_sampling();
    assert!(!bars.needs_frame(ms(150)));
    compare(&bars);
    bars.sample(c, ms(200), metrics(), (true, true), false);
    assert_eq!(bars.wake_deadline(ms(0)), Some(ms(950)));
    compare(&bars);
    bars.retain(|id| *id != b);
    bars.reduced_motion = true;
    bars.sample(d, ms(1000), metrics(), (true, false), false);
    compare(&bars);
    assert!(bars.fades.is_empty());

    bars.reduced_motion = false;
    bars.sample(c, Duration::MAX, metrics(), (true, false), true);
    assert_eq!(indexed(&bars, Duration::MAX), (false, None));
}

#[test]
#[ignore = "manual CPU benchmark for scheduling scrollbar fades"]
fn profile_scrollbar_fade_deadlines() {
    use std::{hint::black_box, time::Instant};
    let mut bars = Scrollbars::default();
    for raw in 1_u64..=4_096 {
        bars.sample(
            NodeId::from(raw),
            Duration::from_millis(raw),
            metrics(),
            (raw <= 16, false),
            false,
        );
    }
    let mut times = [Vec::with_capacity(400), Vec::with_capacity(400)];
    for step in 0..440 {
        let now = Duration::from_micros(798_000 + (step * 337 % 22_000) as u64);
        let mut results = [(false, None); 2];
        for path in [step % 2, 1 - step % 2] {
            let start = Instant::now();
            results[path] = black_box(if path == 0 {
                scan(&bars, black_box(now))
            } else {
                indexed(&bars, black_box(now))
            });
            let elapsed = start.elapsed();
            if step >= 40 {
                times[path].push(elapsed);
            }
        }
        assert_eq!(results[0], results[1]);
    }
    for (label, samples) in ["scan", "indexed"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[200], samples[380]);
    }
}
