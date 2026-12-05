use super::*;
use parley::InlineBoxKind;
use std::{hint::black_box, time::Instant};

fn objects(count: usize) -> Vec<PositionedInlineBox> {
    (0..count)
        .map(|index| PositionedInlineBox {
            // Unequal heights and reversed positions within each row.
            x: (index % 5) as f32 * 30.,
            y: (index / 5) as f32 * 28.5 + (4 - index % 5) as f32 * 2.25,
            width: 24.,
            height: 13. + (index % 11) as f32 * 3.25,
            baseline: None,
            id: index as u64,
            kind: InlineBoxKind::InFlow,
        })
        .collect()
}

fn visible(object: &PositionedInlineBox, origin: f64, height: f64) -> bool {
    let y = origin + f64::from(object.y);
    y + f64::from(object.height) >= 0. && y <= height
}

#[test]
fn candidates_match_full_scan_in_paint_order() {
    for count in [0, 1, 32, 33, 395] {
        let mut objects = objects(count);
        if count > 100 {
            objects[32].height = 299.;
            objects[64].y = 21.25;
            objects[100].y = -20.25;
        }
        let windows = AttachmentWindows::new(&objects);
        for step in -32..1200 {
            let origin = -f64::from(step) * 2.125;
            for height in [0., 1.125, 112.5] {
                let visible_ids = |boxes: &[PositionedInlineBox]| {
                    boxes
                        .iter()
                        .filter(|object| visible(object, origin, height))
                        .map(|object| object.id)
                        .collect::<Vec<_>>()
                };
                assert_eq!(
                    visible_ids(windows.candidates(&objects, origin, 0., height)),
                    visible_ids(&objects),
                    "count {count}, origin {origin}, height {height}"
                );
            }
        }
    }
}

#[test]
#[ignore = "manual CPU benchmark for rich-text attachment lookup"]
fn profile_attachment_windows() {
    let objects = objects(32_768);
    let windows = AttachmentWindows::new(&objects);
    let mut timings = [Vec::new(), Vec::new()];
    let mut visits = [Vec::new(), Vec::new()];
    for step in 0..600 {
        let origin = -201.375 - step as f64 * 293.375;
        let mut counts = [0; 2];
        for run in 0..2 {
            let index = (step % 2) ^ run;
            let started = Instant::now();
            let candidates = if index == 0 {
                objects.as_slice()
            } else {
                windows.candidates(&objects, origin, 0., 240.)
            };
            counts[index] = black_box(candidates)
                .iter()
                .filter(|object| visible(object, origin, 240.))
                .count();
            timings[index].push(started.elapsed());
            visits[index].push(candidates.len());
        }
        assert_eq!(counts[0], counts[1]);
        assert!(counts[0] > 0);
    }
    for samples in &mut timings {
        samples.sort_unstable();
    }
    for samples in &mut visits {
        samples.sort_unstable();
    }
    eprintln!(
        "full {:?} p50 {:?} p95; windows {:?} p50 {:?} p95; median candidates {} -> {}",
        timings[0][300],
        timings[0][570],
        timings[1][300],
        timings[1][570],
        visits[0][300],
        visits[1][300],
    );
}
