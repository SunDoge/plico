use crate::{HostView, Source};
use plico::{VirtualClock, prelude::*};
use plico_renderer::{
    FrameSource, GesturePhase, Point, Scene, TextContext, UiEvent, WheelDeltaMode, WheelEvent,
    scene::{SceneParts, SceneScratch, patch_presented_scene},
};
use std::time::Duration;

struct Split {
    stationary: usize,
    sticky_ancestor: bool,
}

impl HostView for Split {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext) {
        row(cx).width(460.).height(160.).gap(16.) + |cx| {
            let wrapper = column(cx).width(200.).height(150.);
            let wrapper = if self.sticky_ancestor { wrapper.sticky(2.) } else { wrapper };
            wrapper + |cx| {
                column(cx).width(200.).height(150.).scroll_y(true) + |cx| {
                    for section in 0..3_u64 {
                        cx.keyed(section, |cx| {
                            column(cx).height(26.).width(180.).shrink(0.).sticky(0.).sticky_push(true)
                                .clip(true).scale(0.95, 1.).background(Color::Accent) + |cx|
                            {
                                checkbox(cx, "Left section", &mut false);
                            };
                            for row in 0..4_u64 {
                                cx.keyed(row, |cx| {
                                    column(cx).height(26.).width(170.).shrink(0.) + |cx| {
                                        text!(cx, "Row {row}");
                                    };
                                });
                            }
                        });
                    }
                };
            };
            column(cx).width(220.).height(150.).scroll_y(true) + |cx| {
                column(cx).height(28.).width(215.).shrink(0.).sticky(6.) + |cx| {
                    text(cx, "Stationary heading");
                };
                for row in 0..self.stationary {
                    cx.keyed(row, |cx| {
                        column(cx).height(28.).width(215.).shrink(0.) + |cx| {
                            text!(cx, "Details {row}");
                        };
                    });
                }
            };
        };
    }
}

fn scroll_left(source: &mut Source<Split>, delta: f64) {
    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point { x: 190., y: 83. },
                delta_x: 0.,
                delta_y: delta,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Default::default(),
            }))
            .handled
    );
}

#[test]
fn local_sticky_projection_matches_full_placement_through_push_and_reversal() {
    let clock = VirtualClock::default();
    let split = || Split {
        stationary: 64,
        sticky_ancestor: false,
    };
    let mut sources = [
        Source::with_clock(split(), clock.clone()),
        Source::with_clock(split(), clock.clone()),
    ];
    let mut text = TextContext::new();
    let mut scenes = [Scene::new(), Scene::new()];
    for (source, scene) in sources.iter_mut().zip(&mut scenes) {
        source
            .render_frame(scene, &mut text, (480, 200), 1.)
            .unwrap();
    }
    let left_header = sources[0]
        .adapter
        .placed
        .iter()
        .find(|node| node.paint.sticky_insets.top() == Some(0.))
        .unwrap()
        .node_id;
    let right_header = sources[0]
        .adapter
        .placed
        .iter()
        .find(|node| node.paint.sticky_insets.top() == Some(6.))
        .unwrap()
        .node_id;
    for (delta, pinned_y) in [(60., 0.), (60., -16.), (-120., 0.)] {
        clock.advance(Duration::from_millis(16)).unwrap();
        for (path, (source, scene)) in sources.iter_mut().zip(&mut scenes).enumerate() {
            scroll_left(source, delta);
            source.adapter.font_dirty = path == 1;
            source
                .render_frame(scene, &mut text, (480, 200), 1.)
                .unwrap();
        }
        let [local, full] = &sources;
        assert!(local.adapter.stats.flatten_visits < local.adapter.placed.len() / 2);
        assert_eq!(
            full.adapter.stats.flatten_visits,
            local.adapter.placed.len()
        );
        assert_eq!(
            local.adapter.shifted_vertical_sticky,
            full.adapter.shifted_vertical_sticky
        );
        assert!(
            local
                .adapter
                .shifted_vertical_sticky
                .contains(&right_header)
        );
        assert_eq!(
            local.adapter.shifted_vertical_sticky.contains(&left_header),
            delta > 0.
        );
        assert_eq!(
            local.adapter.placed[local.adapter.placed_indices[&left_header]].rect[1],
            local.adapter.placed[local.adapter.scroll_indices[0]]
                .scroll
                .port[1]
                + pinned_y
        );
        for (actual, expected) in local.adapter.placed.iter().zip(&full.adapter.placed) {
            assert_eq!(actual.rect, expected.rect);
            assert_eq!(actual.content_origin, expected.content_origin);
            assert_eq!(actual.world_transform, expected.world_transform);
            assert_eq!(actual.clip, expected.clip);
            assert_eq!(actual.own_clip, expected.own_clip);
            assert_eq!(actual.scroll, expected.scroll);
        }
        // Use the same encoder for the oracle so offscreen subtree culling
        // does not change which clipped commands appear in the comparison.
        let port = local.adapter.scene_scroll_roots[0];
        let mut oracle = Scene::new();
        let mut parts = SceneParts::default();
        parts.set_scroll_roots(
            &[port],
            full.adapter.placed_ancestors(port).map(|node| node.node_id),
        );
        patch_presented_scene(
            &mut oracle,
            &full.adapter.placed,
            &[],
            &mut text,
            (480, 200),
            crate::adapter::rgb(full.engine.theme().surface),
            1.,
            &mut parts,
            &mut SceneScratch::default(),
            None,
            &[],
        );
        let [local_scene, full_scene] = [&scenes[0], &oracle].map(|scene| {
            let mut expanded = Scene::new();
            expanded.append_scene(scene.clone(), kurbo::Affine::IDENTITY);
            expanded
        });
        assert_eq!(local_scene.commands.len(), full_scene.commands.len());
        for (actual, expected) in local_scene.commands.iter().zip(full_scene.commands.iter()) {
            assert_eq!(actual, expected);
        }
        for y in [5., 20.5, 30., 44., 90., 132.] {
            let point = Point { x: 50., y };
            assert_eq!(local.hit_test(point), full.hit_test(point));
        }
    }
}

#[test]
fn scrollport_beneath_sticky_ancestor_uses_full_placement() {
    let mut source = Source::new(Split {
        stationary: 64,
        sticky_ancestor: true,
    });
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (480, 200), 1.)
        .unwrap();
    scroll_left(&mut source, 60.);
    source
        .render_frame(&mut scene, &mut text, (480, 200), 1.)
        .unwrap();
    assert_eq!(
        source.adapter.stats.flatten_visits,
        source.adapter.placed.len()
    );
}

#[test]
#[ignore = "manual CPU benchmark for local projection of a pane with sticky headings"]
fn profile_vertical_sticky_scroll_projection() {
    use std::{hint::black_box, time::Instant};

    let split = || Split {
        stationary: 2_048,
        sticky_ancestor: false,
    };
    let mut sources = [Source::new(split()), Source::new(split())];
    let mut text = TextContext::new();
    let ids = sources.each_mut().map(|source| {
        source.build_frame(&mut text, 480, 200);
        source
            .adapter
            .placed
            .iter()
            .find(|node| node.paint.sticky_insets.top() == Some(0.))
            .unwrap()
            .node_id
    });
    let mut times = [Vec::with_capacity(160), Vec::with_capacity(160)];
    for step in 0..180 {
        let mut metrics = [None; 2];
        for path in [step % 2, 1 - step % 2] {
            let source = &mut sources[path];
            let adapter = &mut source.adapter;
            let port = adapter.placed[adapter.scroll_indices[0]].node_id;
            let root = adapter.nodes[&source.engine.root()].id;
            adapter.stats = Default::default();
            adapter.geometry_dirty = false;
            adapter.scroll_dirty = true;
            adapter
                .scroll_offsets
                .set_axis(port, 1, if step % 2 == 0 { 76.25 } else { 120.5 });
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

            let heading = &adapter.placed[adapter.placed_indices[&ids[path]]];
            metrics[path] = Some(black_box((heading.rect, heading.world_transform)));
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
