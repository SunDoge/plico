use crate::{HostView, Source};
use plico::{VirtualClock, prelude::*};
use plico_renderer::{
    FrameSource, GesturePhase, Point, Scene, TextContext, UiEvent, WheelDeltaMode, WheelEvent,
};
use std::time::Duration;

struct NestedSplit(usize);

impl HostView for NestedSplit {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext) {
        row(cx).width(480.).height(160.).gap(16.) + |cx| {
            column(cx).width(210.).height(150.).scroll_y(true) + |cx| {
                column(cx).width(170.).height(110.).scroll_y(true).shrink(0.) + |cx| {
                    for key in 0..6_u64 {
                        cx.keyed(key, |cx| {
                            column(cx).width(150.).height(30.).shrink(0.) + |cx| {
                                text!(cx, "Nested item {key}");
                            };
                        });
                    }
                };
                column(cx).height(300.).shrink(0.) + |cx| {
                    text(cx, "Outer content");
                };
            };
            column(cx).width(210.).height(150.).clip(true) + |cx| {
                for key in 0..self.0 {
                    cx.keyed(key, |cx| {
                        column(cx).height(22.).width(190.).shrink(0.) + |cx| {
                            text!(cx, "Stationary item {key}");
                        };
                    });
                }
            };
        };
    }
}

#[test]
fn nested_wheel_handoff_projects_the_outer_branch_once() {
    let clock = VirtualClock::default();
    let mut sources = [
        Source::with_clock(NestedSplit(80), clock.clone()),
        Source::with_clock(NestedSplit(80), clock.clone()),
    ];
    let mut scenes = [Scene::new(), Scene::new()];
    let mut text = TextContext::new();
    for (source, scene) in sources.iter_mut().zip(&mut scenes) {
        source
            .render_frame(scene, &mut text, (500, 200), 1.)
            .unwrap();
    }
    for (delta, expected_offsets) in [(30., [0., 30.]), (90., [50., 70.]), (-100., [20., 0.])] {
        clock.advance(Duration::from_millis(16)).unwrap();
        for (path, (source, scene)) in sources.iter_mut().zip(&mut scenes).enumerate() {
            assert!(
                source
                    .handle_event(UiEvent::Wheel(WheelEvent {
                        position: Point { x: 60., y: 48. },
                        delta_x: 0.,
                        delta_y: delta,
                        delta_mode: WheelDeltaMode::Pixel,
                        phase: GesturePhase::Changed,
                        modifiers: Default::default(),
                    }))
                    .handled
            );
            source.adapter.font_dirty = path == 1;
            source
                .render_frame(scene, &mut text, (500, 200), 1.)
                .unwrap();
        }
        let [local, full] = &sources;
        assert_eq!(local.adapter.stats.flatten_patches, 1);
        assert!(local.adapter.stats.flatten_visits < local.adapter.placed.len() / 2);
        assert_eq!(
            full.adapter.stats.flatten_visits,
            local.adapter.placed.len()
        );
        assert_eq!(local.adapter.scroll_indices.len(), 2);
        let [outer, inner] =
            [0, 1].map(|slot| &local.adapter.placed[local.adapter.scroll_indices[slot]]);
        assert_eq!(
            [outer.scroll.offset[1], inner.scroll.offset[1]],
            expected_offsets
        );
        assert_eq!(
            local.adapter.scene_scroll_roots,
            [if delta == 30. {
                inner.node_id
            } else {
                outer.node_id
            }]
        );
        for (actual, expected) in local.adapter.placed.iter().zip(&full.adapter.placed) {
            assert_eq!(actual.rect, expected.rect);
            assert_eq!(actual.content_origin, expected.content_origin);
            assert_eq!(actual.world_transform, expected.world_transform);
            assert_eq!(actual.own_clip, expected.own_clip);
            assert_eq!(actual.clip, expected.clip);
            assert_eq!(actual.scroll, expected.scroll);
        }
        for y in [8., 19.5, 48., 56., 79., 128.] {
            let point = Point { x: 60., y };
            assert_eq!(local.hit_test(point), full.hit_test(point));
        }
    }
}

#[test]
#[ignore = "manual CPU benchmark for projecting nested scrollports changed in the same frame"]
fn profile_nested_scroll_projection() {
    use std::{hint::black_box, time::Instant};

    let mut sources = [
        Source::new(NestedSplit(2_048)),
        Source::new(NestedSplit(2_048)),
    ];
    let mut text = TextContext::new();
    for source in &mut sources {
        source.build_frame(&mut text, 500, 200);
    }
    let mut times = [Vec::with_capacity(160), Vec::with_capacity(160)];
    for step in 0..180 {
        let mut metrics = [None; 2];
        for path in [step % 2, 1 - step % 2] {
            let source = &mut sources[path];
            let adapter = &mut source.adapter;
            let [outer, inner] =
                [0, 1].map(|slot| adapter.placed[adapter.scroll_indices[slot]].node_id);
            let root = adapter.nodes[&source.engine.root()].id;
            adapter.stats = Default::default();
            adapter.geometry_dirty = false;
            adapter.scroll_dirty = true;
            let offset = if step % 2 == 0 { 24.25 } else { 48.5 };
            adapter.scroll_offsets.set_axis(outer, 1, offset);
            adapter.scroll_offsets.set_axis(inner, 1, offset);
            let start = Instant::now();
            let patch = if path == 0 {
                adapter.rebuild_placed(root);
                Vec::new()
            } else {
                adapter.project_changed_scrollports()
            };
            assert!(!adapter.reconcile_scroll_offsets(&patch));
            adapter.scroll_offsets.clear_changes();
            let elapsed = start.elapsed();

            let nested = &adapter.placed[adapter.placed_indices[&inner]];
            metrics[path] = Some(black_box((nested.rect, nested.scroll)));
            if step >= 20 {
                times[path].push(elapsed);
            }
        }
        assert_eq!(metrics[0], metrics[1]);
    }
    for (label, samples) in ["full", "local"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[80], samples[152]);
    }
}
