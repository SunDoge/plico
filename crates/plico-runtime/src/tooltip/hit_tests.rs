use super::*;
use crate::{HostView, Source};
use plico::prelude::*;
use plico_renderer::{FrameSource, TextContext};

fn flat_hit(adapter: &Adapter, point: Point) -> Option<NodeId> {
    adapter
        .placed
        .iter()
        .rev()
        .find(|node| adapter.visual_contains(node.node_id, point.x, point.y))
        .map(|node| node.node_id)
}

#[test]
fn tooltip_hit_preserves_passive_occlusion_and_transformed_overflow() {
    struct View;
    impl HostView for View {
        #[component]
        #[rustfmt::skip]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(320).height(160) + |cx| {
                column(cx).tooltip("back tip").absolute(0., 0.).width(120).height(36) + |_| {};
                column(cx).absolute(0., 0.).width(40).height(36).background(plico::Color::Surface) + |_| {};
                column(cx).absolute(130., 0.).width(30).height(50) + |cx| {
                    column(cx).tooltip("overflow tip").width(70).height(32).translate(50., 0.) + |_| {};
                };
                column(cx).absolute(130., 60.).width(30).height(50).clip(true) + |cx| {
                    column(cx).tooltip("clipped tip").width(70).height(32).translate(50., 0.) + |_| {};
                };
            };
        }
    }
    let mut source = Source::new(View);
    source.build_frame(&mut TextContext::new(), 320, 160);
    for y in (4..128).step_by(5) {
        for x in (3..295).step_by(7) {
            let point = Point {
                x: f64::from(x),
                y: f64::from(y),
            };
            let expected = flat_hit(&source.adapter, point);
            assert_eq!(
                source
                    .adapter
                    .visual_at(point, |_| true)
                    .map(|node| node.node_id),
                expected
            );
        }
    }
    for (y, x, expected) in [
        (18, 15, None),
        (18, 68, Some("back tip")),
        (18, 199, Some("overflow tip")),
        (78, 199, None),
    ] {
        source.adapter.tips.pointer = Some(Point {
            x: f64::from(x),
            y: f64::from(y),
        });
        let actual = match source.adapter.tooltip_hover(&source.engine) {
            Some(Target::Node(node)) => source.engine.tooltip_text(node),
            _ => None,
        };
        assert_eq!(actual, expected);
    }
}

#[test]
#[ignore = "manual CPU benchmark for tooltip pointer queries in a long scrolling list"]
fn profile_tooltip_visual_hit() {
    use std::{hint::black_box, time::Instant};

    struct List;
    impl HostView for List {
        #[component]
        #[rustfmt::skip]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(320).height(240).scroll_y(true) + |cx| {
                for row in 0_u64..4_096 {
                    column(cx).key(row).tooltip("Row tips").width(80).height(24).shrink(0.) + |_| {};
                }
            };
        }
    }
    let mut source = Source::new(List);
    source.build_frame(&mut TextContext::new(), 340, 260);
    let adapter = &source.adapter;
    let mut times = [Vec::with_capacity(200), Vec::with_capacity(200)];
    for step in 0..220 {
        let point = Point {
            x: 20.,
            y: 5. + (step * 73 % 225) as f64,
        };
        let mut found = [None, None];
        for path in [step % 2, 1 - step % 2] {
            let start = Instant::now();
            found[path] = black_box(if path == 0 {
                flat_hit(adapter, black_box(point))
            } else {
                adapter
                    .visual_at(black_box(point), |_| true)
                    .map(|node| node.node_id)
            });
            if step >= 20 {
                times[path].push(start.elapsed());
            }
        }
        assert!(found[0].is_some());
        assert_eq!(found[0], found[1]);
    }
    for (label, samples) in ["flat", "indexed"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[100], samples[190]);
    }
}
