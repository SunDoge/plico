use crate::{HostView, Source};
use plico::{VirtualClock, prelude::*};
use plico_renderer::{
    FrameSource, GesturePhase, Point, Scene, TextContext, UiEvent, WheelDeltaMode, WheelEvent,
};
use std::time::Duration;

struct Split {
    direction: Direction,
    sticky: bool,
    both_axes: bool,
    stationary: u64,
}

impl HostView for Split {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext) {
        row(cx).width(480.).height(170.).gap(16.) + |cx| {
            column(cx).width(200.).height(150.).scroll_x(true).scroll_y(self.both_axes).direction(self.direction)
                .radius(8.) + |cx|
            {
                row(cx).width(600.).height(250.).shrink(0.) + |cx| {
                    for cell in 0..6_u64 {
                        let tile = column(cx).key(cell).width(100.).height(90.).shrink(0.)
                            .background(if cell % 2 == 0 { Color::Accent } else { Color::Panel });
                        let tile = if self.sticky && cell == 3 {
                            tile.sticky_inline_start(12.).sticky_inline_end(10.)
                        } else {
                            tile
                        };
                        tile + |cx| {
                            text!(cx, "Cell {cell}");
                        };
                    }
                };
            };
            column(cx).width(234.).height(170.).clip(true) + |cx| {
                for row in 0..self.stationary {
                    cx.keyed(row, |cx| {
                        column(cx).width(180.).height(22.).shrink(0.) + |cx| {
                            text!(cx, "Details {row}");
                        };
                    });
                }
            };
        };
    }
}

fn scene_commands(scene: &Scene) -> Scene {
    let mut expanded = Scene::new();
    expanded.append_scene(scene.clone(), kurbo::Affine::IDENTITY);
    expanded
}

#[test]
fn horizontal_projection_matches_full_layout_in_ltr_rtl_and_with_sticky_cells() {
    for (direction, sticky, both_axes) in [
        (Direction::Ltr, false, false),
        (Direction::Rtl, false, false),
        (Direction::Ltr, true, false),
        (Direction::Rtl, true, false),
        (Direction::Ltr, true, true),
        (Direction::Rtl, true, true),
    ] {
        let clock = VirtualClock::default();
        let split = || Split {
            direction,
            sticky,
            both_axes,
            stationary: 64,
        };
        let mut sources = [
            Source::with_clock(split(), clock.clone()),
            Source::with_clock(split(), clock.clone()),
        ];
        let mut text = TextContext::new();
        let mut scenes = [Scene::new(), Scene::new()];
        for (source, scene) in sources.iter_mut().zip(&mut scenes) {
            source
                .render_frame(scene, &mut text, (500, 200), 1.)
                .unwrap();
        }
        let sign = if direction == Direction::Ltr { 1. } else { -1. };
        let initial = sources[0].adapter.placed[sources[0].adapter.scroll_indices[0]]
            .scroll
            .offset;
        for (step, inline) in [77.25, 100.5, -49.5, 100.75].into_iter().enumerate() {
            clock.advance(Duration::from_millis(16)).unwrap();
            for (path, (source, scene)) in sources.iter_mut().zip(&mut scenes).enumerate() {
                assert!(
                    source
                        .handle_event(UiEvent::Wheel(WheelEvent {
                            position: Point { x: 105., y: 44. },
                            delta_x: sign * inline,
                            delta_y: if both_axes { 7.25 } else { 0. },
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
            let visits = local.adapter.stats.flatten_visits;
            assert!(visits > 0 && visits < local.adapter.placed.len() / 2);
            assert_eq!(
                full.adapter.stats.flatten_visits,
                local.adapter.placed.len()
            );
            for (actual, expected) in local.adapter.placed.iter().zip(&full.adapter.placed) {
                assert_eq!(actual.node_id, expected.node_id);
                assert_eq!(actual.rect, expected.rect, "{direction:?} {sticky} {step}");
                assert_eq!(actual.content_origin, expected.content_origin);
                assert_eq!(actual.world_transform, expected.world_transform);
                assert_eq!(actual.clip, expected.clip);
                assert_eq!(actual.scroll, expected.scroll);
            }
            if sticky {
                let port = local.adapter.placed[local.adapter.scroll_indices[0]]
                    .scroll
                    .port;
                let cell = local
                    .adapter
                    .placed
                    .iter()
                    .find(|node| node.paint.sticky_insets.horizontal())
                    .unwrap();
                let (left, right) = if direction == Direction::Ltr {
                    (12., 10.)
                } else {
                    (10., 12.)
                };
                assert!(cell.rect[0] >= port[0] + left && cell.rect[2] <= port[2] - right);
            }
            let [actual, expected] = scenes.each_ref().map(scene_commands);
            assert_eq!(
                actual.commands.len(),
                expected.commands.len(),
                "{direction:?} {sticky} {step}"
            );
            for (index, (actual, expected)) in actual
                .commands
                .iter()
                .zip(expected.commands.iter())
                .enumerate()
            {
                assert_eq!(
                    actual, expected,
                    "{direction:?} {sticky} {step}, command {index}"
                );
            }
            for x in [4., 45., 105., 164., 205., 245.] {
                for y in [8., 24.5, 49., 96., 147.] {
                    let point = Point { x, y };
                    assert_eq!(local.hit_test(point), full.hit_test(point), "{point:?}");
                }
            }
            if step == 0 {
                let offset = local.adapter.placed[local.adapter.scroll_indices[0]]
                    .scroll
                    .offset;
                assert_eq!(offset[0], initial[0] + (sign * inline) as f32);
                assert_eq!(offset[1], if both_axes { 7.25 } else { 0. });
            }
        }
    }
}

#[test]
#[ignore = "manual CPU benchmark for horizontal scroll projection"]
fn profile_horizontal_scroll_projection() {
    use std::{hint::black_box, time::Instant};

    let split = || Split {
        direction: Direction::Ltr,
        sticky: true,
        both_axes: false,
        stationary: 2_048,
    };
    let mut sources = [Source::new(split()), Source::new(split())];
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
            let port = adapter.placed[adapter.scroll_indices[0]].node_id;
            let root = adapter.nodes[&source.engine.root()].id;
            adapter.stats = Default::default();
            adapter.geometry_dirty = false;
            adapter.scroll_dirty = true;
            adapter
                .scroll_offsets
                .set_axis(port, 0, if step % 2 == 0 { 180.25 } else { 230.5 });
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
            let sticky = adapter
                .placed
                .iter()
                .find(|node| node.paint.sticky_insets.horizontal())
                .unwrap();
            metrics[path] = Some(black_box((sticky.rect, sticky.clip)));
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
