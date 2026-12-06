use crate::{HostView, Source};
use plico::{VirtualClock, prelude::*};
use plico_renderer::{
    FrameSource, GesturePhase, Point, Scene, TextContext, UiEvent, WheelDeltaMode, WheelEvent,
    scene::{SceneParts, SceneScratch, patch_presented_scene},
};
use std::time::Duration;

struct Panes(usize);

impl HostView for Panes {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext) {
        row(cx).width(500.).height(150.).gap(12.) + |cx| {
            for pane in 0..2_u64 {
                cx.keyed(pane, |cx| {
                    column(cx).width(132.).height(150.).scroll_y(true).radius(8.) + |cx| {
                        for row in 0..12_u64 {
                            cx.keyed(row, |cx| {
                                column(cx).height(25.).width(110.).shrink(0.) + |cx| {
                                    text!(cx, "Pane {pane} row {row}");
                                };
                            });
                        }
                    };
                });
            }
            column(cx).width(200.).height(150.).clip(true) + |cx| {
                for row in 0..self.0 {
                    cx.keyed(row, |cx| {
                        column(cx).height(22.).width(180.).shrink(0.) + |cx| {
                            text!(cx, "Stationary item {row}");
                        };
                    });
                }
            };
        };
    }
}

#[test]
fn independent_scrollports_patch_both_branches_and_reuse_the_stationary_scene() {
    let clock = VirtualClock::default();
    let mut sources = [
        Source::with_clock(Panes(96), clock.clone()),
        Source::with_clock(Panes(96), clock.clone()),
    ];
    let mut scenes = [Scene::new(), Scene::new()];
    let mut text = TextContext::new();
    for (source, scene) in sources.iter_mut().zip(&mut scenes) {
        source
            .render_frame(scene, &mut text, (500, 160), 1.)
            .unwrap();
    }
    let [left, right] = [0, 1].map(|slot| {
        let adapter = &sources[0].adapter;
        adapter.placed[adapter.scroll_indices[slot]].node_id
    });

    for step in 1..=4 {
        clock.advance(Duration::from_millis(16)).unwrap();
        for (path, (source, scene)) in sources.iter_mut().zip(&mut scenes).enumerate() {
            for (x, delta) in [(56., 7.25), (188., 12.5)] {
                assert!(
                    source
                        .handle_event(UiEvent::Wheel(WheelEvent {
                            position: Point { x, y: 55. },
                            delta_x: 0.,
                            delta_y: delta,
                            delta_mode: WheelDeltaMode::Pixel,
                            phase: GesturePhase::Changed,
                            modifiers: Default::default(),
                        }))
                        .handled
                );
            }
            source.adapter.font_dirty = path == 1;
            source
                .render_frame(scene, &mut text, (500, 160), 1.)
                .unwrap();
        }
        let [local, full] = &sources;
        assert_eq!(local.adapter.scene_scroll_roots, [left, right]);
        assert_eq!(local.adapter.stats.flatten_patches, 2);
        assert_eq!(local.adapter.stats.flatten_visits, 50);
        assert_eq!(
            full.adapter.stats.flatten_visits,
            local.adapter.placed.len()
        );
        if step > 1 {
            assert!(local.adapter.stats.scene_parts_reused > 0);
            assert_eq!(local.adapter.stats.scene_parts_rebuilt, 0);
        }
        assert!(scenes[0].scroll_paint().is_none());
        for (id, offset) in [(left, 7.25), (right, 12.5)] {
            let node = &local.adapter.placed[local.adapter.placed_indices[&id]];
            assert_eq!(node.scroll.offset[1], offset * step as f32);
        }
        for (a, b) in local.adapter.placed.iter().zip(&full.adapter.placed) {
            assert_eq!(a.node_id, b.node_id);
            assert_eq!(a.rect, b.rect);
            assert_eq!(a.content_origin, b.content_origin);
            assert_eq!(a.world_transform, b.world_transform);
            assert_eq!(a.clip, b.clip);
            assert_eq!(a.scroll, b.scroll);
        }
        for y in [5., 26.25, 52., 125., 152.] {
            for x in [56., 134., 188., 310.] {
                let point = Point { x, y };
                assert_eq!(local.hit_test(point), full.hit_test(point));
            }
        }

        // Use one encoder for both paths to compare retained commands
        // independently of the full renderer's offscreen culling policy.
        let mut oracle = Scene::new();
        let mut parts = SceneParts::default();
        parts.set_scroll_roots(
            &[left, right],
            [left, right]
                .into_iter()
                .flat_map(|id| full.adapter.placed_ancestors(id).map(|n| n.node_id)),
        );
        patch_presented_scene(
            &mut oracle,
            &full.adapter.placed,
            &[],
            &mut text,
            (500, 160),
            crate::adapter::rgb(full.engine.theme().surface),
            1.,
            &mut parts,
            &mut SceneScratch::default(),
            None,
            &[],
        );
        let [actual, expected] = [&scenes[0], &oracle].map(|scene| {
            let mut expanded = Scene::new();
            expanded.append_scene(scene.clone(), kurbo::Affine::IDENTITY);
            expanded
        });
        assert_eq!(actual.commands.len(), expected.commands.len());
        for (a, b) in actual.commands.iter().zip(expected.commands.iter()) {
            assert_eq!(a, b);
        }
    }
}

#[test]
#[ignore = "manual CPU benchmark for independently projecting two scrollports"]
fn profile_disjoint_scroll_projection() {
    use std::{hint::black_box, time::Instant};

    let mut sources = [Source::new(Panes(2_048)), Source::new(Panes(2_048))];
    let mut text = TextContext::new();
    for source in &mut sources {
        source.build_frame(&mut text, 500, 160);
    }
    let mut times = [Vec::with_capacity(160), Vec::with_capacity(160)];
    for step in 0..180 {
        let mut metrics = [None; 2];
        for path in [step % 2, 1 - step % 2] {
            let source = &mut sources[path];
            let adapter = &mut source.adapter;
            let [left, right] =
                [0, 1].map(|slot| adapter.placed[adapter.scroll_indices[slot]].node_id);
            let root = adapter.nodes[&source.engine.root()].id;
            adapter.stats = Default::default();
            adapter.geometry_dirty = false;
            adapter.scroll_dirty = true;
            let offset = if step % 2 == 0 { 24.25 } else { 48.5 };
            adapter.scroll_offsets.set_axis(left, 1, offset);
            adapter.scroll_offsets.set_axis(right, 1, offset * 2.);
            let start = Instant::now();
            let patches = if path == 0 {
                adapter.rebuild_placed(root);
                Vec::new()
            } else {
                let patches = adapter.project_changed_scrollports();
                assert_eq!(patches.len(), 2);
                patches
            };
            assert!(!adapter.reconcile_scroll_offsets(&patches));
            adapter.scroll_offsets.clear_changes();
            let elapsed = start.elapsed();

            metrics[path] = Some(black_box([left, right].map(|id| {
                let node = &adapter.placed[adapter.placed_indices[&id] + 1];
                (node.rect, node.clip)
            })));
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
