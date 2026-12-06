use crate::{HostView, Source};
use plico::prelude::*;
use plico_renderer::{FrameSource, TextContext};

struct Rows {
    count: usize,
    active: Vec<usize>,
}

impl HostView for Rows {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        self.active.clear();
        column(cx)
            .width(180)
            .height(160)
            .scroll_y(true)
            .children(|cx| {
                for index in 0..self.count {
                    let handle = cx.node_handle(index);
                    if cx.is_hovered(handle) {
                        self.active.push(index);
                    }
                    let row = column(cx).handle(handle).width(130).height(24).shrink(0.);
                    match index {
                        1 => row.translate(0., -10.).end(),
                        2 => row.disabled(true).end(),
                        _ => row.end(),
                    };
                }
            });
    }
}

fn rows(count: usize) -> Source<Rows> {
    let mut source = Source::new(Rows {
        count: count + 1,
        active: Vec::new(),
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 260, 220);
    source.update(|_| {});
    source.build_frame(&mut text, 260, 220);
    assert_eq!(source.engine.hover_region_count(), count);
    source
}

#[test]
fn indexed_hover_matches_direct_observers_for_overlap_clipping_and_leave() {
    let mut indexed = rows(64);
    let mut direct = rows(64);
    for (position, expected) in [
        (Some((8., 18.)), &[0, 1][..]),
        (Some((8., 18.)), &[0, 1]),
        (Some((8., 42.)), &[]),
        (Some((8., 55.)), &[]),
        (Some((8., 150.)), &[6]),
        (Some((8., 168.)), &[]),
        (Some((8., 10.)), &[0]),
        (None, &[]),
    ] {
        indexed.adapter.pointer_position = position;
        let indexed_changed = indexed.adapter.update_hover_regions(&indexed.engine);
        let direct_changed = match position {
            Some((x, y)) => direct
                .adapter
                .update_hover_regions_direct(&direct.engine, x, y),
            None => direct.engine.update_hover_regions(|_| false),
        };
        assert_eq!(indexed_changed, direct_changed);
        for source in [&mut indexed, &mut direct] {
            source
                .engine
                .frame_declarations(|cx| source.view.show(cx))
                .unwrap();
            assert_eq!(source.view.active, expected, "at {position:?}");
        }
    }
}

#[test]
#[ignore = "manual CPU benchmark for geometric hover updates"]
fn profile_hover_regions() {
    use std::{hint::black_box, time::Instant};

    for count in [32, 128, 2048] {
        let mut indexed = rows(count);
        let direct = rows(count);
        let mut times = [Vec::with_capacity(400), Vec::with_capacity(400)];
        for step in 0..440 {
            let y = 1. + (step * 73 % 165) as f64;
            indexed.adapter.pointer_position = Some((8., y));
            let mut changed = [false; 2];
            for path in [step % 2, 1 - step % 2] {
                let start = Instant::now();
                changed[path] = black_box(if path == 0 {
                    direct
                        .adapter
                        .update_hover_regions_direct(&direct.engine, 8., y)
                } else {
                    indexed.adapter.update_hover_regions(&indexed.engine)
                });
                if step >= 40 {
                    times[path].push(start.elapsed());
                }
            }
            assert_eq!(changed[0], changed[1]);
        }
        for (label, samples) in ["direct", "indexed"].into_iter().zip(&mut times) {
            samples.sort_unstable();
            eprintln!(
                "{count} observers {label}: p50 {:?}, p95 {:?}",
                samples[200], samples[380]
            );
        }
    }
}
