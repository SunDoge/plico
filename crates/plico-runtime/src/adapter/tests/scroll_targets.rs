use super::Adapter;
use crate::{HostView, Source};
use plico::prelude::*;
use plico_renderer::{FrameSource, Point, TextContext, scrollbar};
use taffy::NodeId;

struct Ports(usize);

impl HostView for Ports {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).width(240).height(200).scroll_y(true) + |cx| {
            for row in 0..self.0 {
                column(cx).key(row).height(36).width(135).shrink(0.).scroll_y(true) + |cx| {
                    column(cx).height(94).width(110).shrink(0.) + |_| {};
                };
            }
        };
    }
}

fn ports(count: usize) -> Source<Ports> {
    let mut source = Source::new(Ports(count));
    source.build_frame(&mut TextContext::new(), 260, 220);
    assert!(source.adapter.scroll_indices.len() >= count);
    for &index in &source.adapter.scroll_indices {
        source.adapter.placed[index].scroll.opacity = 1.;
    }
    source
}

fn flat_scroll_at(adapter: &Adapter, engine: &plico::Engine, point: Point) -> Option<usize> {
    adapter.scroll_indices.iter().rev().copied().find(|&index| {
        let id = adapter.placed[index].node_id;
        adapter.visual_contains(id, point.x, point.y)
            && adapter.modal_allows(engine, adapter.reverse[&id])
    })
}

type BarHit = (NodeId, scrollbar::ScrollAxis, scrollbar::ScrollbarPart);

fn flat_bar_at(adapter: &Adapter, engine: &plico::Engine, point: Point) -> Option<BarHit> {
    adapter.scroll_indices.iter().rev().find_map(|&index| {
        let node = &adapter.placed[index];
        if !adapter.visual_contains(node.node_id, point.x, point.y)
            || !adapter.modal_allows(engine, adapter.reverse[&node.node_id])
        {
            return None;
        }
        let point = adapter.layout_point(node.node_id, point.x, point.y)?;
        let hit = scrollbar::hit(node, point)?;
        Some((node.node_id, hit.axis, hit.part))
    })
}

#[test]
fn nested_scroll_target_and_scrollbars_match_flat_paint_order() {
    for count in [7, 48] {
        let source = ports(count);
        let adapter = &source.adapter;
        let engine = &source.engine;
        let first = adapter
            .scroll_start_at(engine, Point { x: 20., y: 10. })
            .unwrap();
        assert_eq!(adapter.placed[first].scroll.port[2], 135.);
        let thumb = scrollbar::thumb(&adapter.placed[first], scrollbar::ScrollAxis::Vertical)
            .unwrap()
            .center();
        let (id, _, part) = adapter
            .scrollbar_at(
                engine,
                Point {
                    x: thumb.x,
                    y: thumb.y,
                },
            )
            .unwrap();
        assert_eq!(id, adapter.placed[first].node_id);
        assert_eq!(part, scrollbar::ScrollbarPart::Thumb);
        for y in (2..220).step_by(4) {
            for x in [20, 126, 132, 170, 237, 247] {
                let point = Point {
                    x: f64::from(x),
                    y: f64::from(y),
                };
                assert_eq!(
                    adapter.scroll_start_at(engine, point),
                    flat_scroll_at(adapter, engine, point)
                );
                assert_eq!(
                    adapter.scrollbar_at(engine, point),
                    flat_bar_at(adapter, engine, point)
                );
            }
        }
    }
}

#[test]
#[ignore = "manual CPU benchmark for nested scrollport target lookup"]
fn profile_scroll_port_targets() {
    use std::{hint::black_box, time::Instant};

    let source = ports(2_048);
    let adapter = &source.adapter;
    let engine = &source.engine;
    let mut times = [Vec::with_capacity(200), Vec::with_capacity(200)];
    for step in 0..220 {
        let point = Point {
            x: 132.,
            y: 5. + (step * 73 % 186) as f64,
        };
        let mut results = [None; 2];
        for path in [step % 2, 1 - step % 2] {
            let start = Instant::now();
            results[path] = Some(black_box(if path == 0 {
                (
                    flat_scroll_at(adapter, engine, point),
                    flat_bar_at(adapter, engine, point),
                )
            } else {
                (
                    adapter.scroll_start_at(engine, point),
                    adapter.scrollbar_at(engine, point),
                )
            }));
            if step >= 20 {
                times[path].push(start.elapsed());
            }
        }
        assert_eq!(results[0], results[1]);
    }
    for (label, samples) in ["flat", "indexed"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[100], samples[190]);
    }
}

#[test]
fn scroll_projection_ignores_ports_that_return_to_their_placed_offset() {
    let mut source = ports(48);
    let adapter = &mut source.adapter;
    let first = adapter.scroll_indices[1];
    let second = adapter.scroll_indices[2];
    let first_id = adapter.placed[first].node_id;
    let second_id = adapter.placed[second].node_id;

    adapter.scroll_offsets.set_axis(first_id, 1, 12.);
    adapter.scroll_offsets.set_axis(second_id, 1, 8.);
    assert_eq!(adapter.changed_placed_scrollports().count(), 2);

    adapter.scroll_offsets.set_axis(second_id, 1, 0.);
    assert_eq!(
        adapter.changed_placed_scrollports().collect::<Vec<_>>(),
        [(first, [0., 12.])]
    );
}

#[test]
#[ignore = "manual CPU benchmark for finding and synchronizing changed scroll offsets"]
fn profile_scroll_offset_sync() {
    use std::{hint::black_box, time::Instant};

    let mut source = ports(2_048);
    let adapter = &mut source.adapter;
    let first = adapter.scroll_indices[1];
    let first_id = adapter.placed[first].node_id;
    let patch = first..first + 2;
    let mut times = [Vec::with_capacity(200), Vec::with_capacity(200)];
    for step in 0..220 {
        for path in [step % 2, 1 - step % 2] {
            let old = adapter.placed[first].scroll.offset;
            let next = [0., if old[1] == 12. { 24. } else { 12. }];
            let start = Instant::now();
            adapter.scroll_offsets.set(first_id, next);
            let found = if path == 0 {
                adapter
                    .scroll_offsets
                    .iter()
                    .filter_map(|(id, offset)| {
                        let index = *adapter.placed_indices.get(id)?;
                        (adapter.placed[index].scroll.offset != *offset).then_some((index, *offset))
                    })
                    .fold(None, |prior, item| {
                        assert!(prior.is_none());
                        Some(item)
                    })
            } else {
                let mut changed = adapter.changed_placed_scrollports();
                let first = changed.next();
                assert!(changed.next().is_none());
                first
            };
            // Both paths see the same placement output. Only offset work is timed.
            adapter.placed[first].scroll.offset = next;
            let clamped = adapter.reconcile_scroll_offsets(if path == 1 {
                std::slice::from_ref(&patch)
            } else {
                &[]
            });
            adapter.scroll_offsets.clear_changes();
            let elapsed = start.elapsed();
            assert_eq!(black_box(found), Some((first, next)));
            assert!(!black_box(clamped));
            if step >= 20 {
                times[path].push(elapsed);
            }
        }
    }
    for (label, samples) in ["full", "local"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[100], samples[190]);
    }
}
