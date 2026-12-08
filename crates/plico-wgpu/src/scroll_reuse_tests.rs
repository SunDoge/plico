use super::*;
use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, Point, TextContext, UiEvent, WheelDeltaMode, WheelEvent,
};

pub(crate) fn wheel(delta: f64) -> UiEvent {
    UiEvent::Wheel(WheelEvent {
        position: Point { x: 120., y: 100. },
        delta_x: 0.,
        delta_y: delta,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    })
}

pub(crate) struct ScrollingCards;

impl plico_tree::TreeView for ScrollingCards {
    fn show(&mut self, ui: &mut plico_tree::Ui<'_>) {
        use plico_tree::prelude::*;

        scroll()
            .size(240., 208.)
            .background(Color::Literal(0xeff3f7))
            .show(ui, |ui| {
                column().height(440.).shrink(0.).gap(4.).show(ui, |ui| {
                    for index in 0..20 {
                        box_()
                            .key(index)
                            .size(230., 18.)
                            .shrink(0.)
                            .radius(3.)
                            .background(Color::Literal(0x184680 + index))
                            .show(ui);
                    }
                });
            });
    }
}

#[test]
#[ignore = "requires a GPU adapter"]
fn layout_scroll_reuse_matches_replay_as_overlay_fades_and_returns() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    renderer.scroll_reuse.enabled = true;
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let clock = plico::VirtualClock::default();
    let mut source = plico_tree::TreeSource::with_clock(ScrollingCards, clock.clone());
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    let size = [240, 208];
    let mut previous = None;
    for (ms, delta, reuse) in [
        (0, 0., false),
        (0, 4., true),
        (800, 0., false),
        (900, 0., false),
        (1000, 0., false),
        (1000, 4., true),
    ] {
        clock.set(std::time::Duration::from_millis(ms)).unwrap();
        if delta != 0. {
            assert!(source.handle_event(wheel(delta)).handled);
        }
        source
            .render_frame(&mut scene, &mut text, (size[0], size[1]), 1.)
            .unwrap();
        let plan = renderer
            .plan_scene_frame(&scene, size, [1.; 4], true)
            .unwrap();
        assert_eq!(plan.shift.is_some(), reuse);
        let encoder = renderer.encode_scene_plan(plan).unwrap();
        let actual = renderer.read_frame(encoder, size).unwrap();
        let expected = reference
            .render_scene(&scene, size, [1.; 4], false)
            .unwrap();
        assert!(
            actual == expected,
            "frame at {ms} ms and wheel delta {delta}"
        );
        if ms >= 900 && delta == 0. {
            assert!(
                previous.as_ref() != Some(&actual),
                "fade did not change overlay pixels"
            );
        }
        previous = Some(actual);
    }
}

#[test]
#[ignore = "requires a GPU adapter"]
fn layout_scroll_reuse_matches_replay_with_overlay() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    renderer.scroll_reuse.enabled = true;
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let logical = (240, 208);
    let background = [1.; 4];
    for scale in [1., 1.25, 2.] {
        let size = [
            (f64::from(logical.0) * scale) as u32,
            (f64::from(logical.1) * scale) as u32,
        ];
        let mut source = plico_tree::TreeSource::new(ScrollingCards);
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let mut shifted = 0;
        for delta in [0., 4., 4., 4., 4., -4., -4., 0.25, 4.] {
            if delta != 0. {
                source.handle_event(wheel(delta));
            }
            source
                .render_frame(&mut scene, &mut text, logical, scale)
                .unwrap();
            let hint = scene
                .project_scroll_paint()
                .expect("ordinary scroll paint span")
                .scroll_paint()
                .unwrap();
            let plan = renderer
                .plan_scene_frame(&scene, size, background, true)
                .unwrap();
            let did_shift = plan.shift.is_some();
            if did_shift {
                assert!(
                    hint.overlay < hint.close,
                    "wheel frame should have scrollbar paint"
                );
                shifted += 1;
            }
            if delta == 0.25 {
                assert!(
                    !did_shift,
                    "fractional movement must use normal damage rendering"
                );
            }
            let encoder = renderer.encode_scene_plan(plan).unwrap();
            let actual = renderer.read_frame(encoder, size).unwrap();
            let expected = reference
                .render_scene(&scene, size, background, false)
                .unwrap();
            assert!(
                actual == expected,
                "scale {scale}, offset {}, shift {did_shift}",
                hint.offset[1]
            );
        }
        eprintln!("layout scroll scale={scale} reused {shifted}/8 wheel updates with overlay");
        assert!(
            shifted > 0,
            "ordinary scrolling never reused pixels at {scale}×"
        );
    }
}

#[test]
#[ignore = "requires a GPU adapter"]
fn layout_scroll_reuses_pixels_beside_static_text_in_an_outer_clip() {
    use plico_tree::prelude::*;

    struct Catalog(&'static str);
    impl TreeView for Catalog {
        fn show(&mut self, ui: &mut Ui<'_>) {
            row().size(320., 208.).clip(true).show(ui, |ui| {
                column().size(64., 208.).show(ui, |ui| {
                    text(self.0).font_size(13.).show(ui);
                });
                ScrollingCards.show(ui);
            });
        }
    }

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    renderer.scroll_reuse.enabled = true;
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, 1.25).unwrap();
    reference
        .configure_text(&mut TextContext::new(), 1.25)
        .unwrap();
    let mut source = TreeSource::new(Catalog("Library"));
    let mut scene = Scene::new();
    let size = [400, 260];
    for (delta, sidebar, should_shift) in [
        (0., None, false),
        (4., None, true),
        (4., Some("Games"), false),
        (-4., None, true),
    ] {
        if let Some(sidebar) = sidebar {
            source.update(|view| view.0 = sidebar);
        }
        if delta != 0. {
            source.handle_event(wheel(delta));
        }
        source
            .render_frame(&mut scene, &mut text, (320, 208), 1.25)
            .unwrap();
        let plan = renderer
            .plan_scene_frame(&scene, size, [1.; 4], true)
            .unwrap();
        assert_eq!(plan.shift.is_some(), should_shift, "wheel delta {delta}");
        let encoder = renderer.encode_scene_plan(plan).unwrap();
        let actual = renderer.read_frame(encoder, size).unwrap();
        let expected = reference
            .render_scene(&scene, size, [1.; 4], false)
            .unwrap();
        assert!(actual == expected, "wheel delta {delta}");
    }
}

fn scroll(content: &Scene, offset: f64) -> Scene {
    let mut scene = Scene::new();
    scene.push_clip_layer(Affine::IDENTITY, &Rect::new(8., 16., 248., 224.));
    scene.append_cached_scene(content.clone(), Affine::translate((0., offset)));
    scene.pop_layer();
    scene
}

fn scroll_with_sidebar(content: &Scene, offset: f64, sidebar: Rect, retained: bool) -> Scene {
    let mut scene = scroll(content, offset);
    let mut fragment = Scene::new();
    let receiver = if retained { &mut fragment } else { &mut scene };
    receiver.fill(
        peniko::Fill::NonZero,
        Affine::IDENTITY,
        peniko::Color::BLACK,
        None,
        &sidebar,
    );
    if retained {
        let mut group = Scene::new();
        group.append_cached_scene(fragment, Affine::IDENTITY);
        scene.append_cached_scene(group, Affine::IDENTITY);
    }
    scene
}

#[test]
fn scroll_copy_accepts_static_fills_inside_retained_sibling_fragments() {
    use crate::renderer::scroll_reuse::ScrollFrame;
    use peniko::{Color, Fill};

    let mut rows = Scene::new();
    rows.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::BLACK,
        None,
        &Rect::new(20., 36., 80., 72.),
    );
    let frame = |offset, sidebar, retained| {
        let scene = scroll_with_sidebar(&rows, offset, sidebar, retained);
        ScrollFrame::new(&scene, [256, 240], [1.; 4], None, None)
    };
    let clear_sidebar = Rect::new(0., 0., 4., 12.);
    let previous = frame(0., clear_sidebar, true).unwrap();
    for retained in [false, true] {
        assert!(
            frame(-6., clear_sidebar, retained)
                .unwrap()
                .shift_from(&previous)
                .is_some()
        );
    }
    assert!(
        frame(-6., Rect::new(1., 0., 4., 12.), false)
            .unwrap()
            .shift_from(&previous)
            .is_none()
    );
    assert!(frame(-6., Rect::new(0., 0., 128., 128.), true).is_none());
}

#[test]
fn scroll_copy_proves_that_opacity_groups_move_intact() {
    use crate::renderer::scroll_reuse::ScrollFrame;
    use kurbo::Circle;
    use peniko::{BlendMode, Color, Fill};
    use plico_renderer::filter::{BlurEdge, GaussianBlur};

    let bounds = Rect::new(20., 28., 200., 80.);
    let body = |masked: bool, filtered: bool, alpha| {
        let mut scene = Scene::new();
        let filter = filtered.then_some(GaussianBlur {
            sigma: 2.,
            edge: BlurEdge::Transparent,
        });
        if masked {
            scene.push_layer(
                BlendMode::default(),
                alpha,
                Affine::IDENTITY,
                &Circle::new((44., 60.), 20.),
                filter,
            );
        } else {
            scene.push_layer(
                BlendMode::default(),
                alpha,
                Affine::IDENTITY,
                &bounds,
                filter,
            );
        }
        scene.fill(Fill::NonZero, Affine::IDENTITY, Color::BLACK, None, &bounds);
        scene.pop_layer();
        scene
    };
    let frame = |body: &Scene, offset, previous| {
        ScrollFrame::new(&scroll(body, offset), [256, 240], [1.; 4], None, previous)
    };
    let content = body(false, false, 0.5);
    let before = frame(&content, 0.25, None).unwrap();
    assert!(
        frame(&content, -5.75, Some(&before))
            .unwrap()
            .shift_from(&before)
            .is_some()
    );
    assert!(
        frame(&content, -6., Some(&before))
            .unwrap()
            .shift_from(&before)
            .is_none()
    );
    assert!(
        frame(&body(false, false, 0.7), -5.75, Some(&before))
            .unwrap()
            .shift_from(&before)
            .is_none()
    );
    assert!(frame(&body(true, false, 0.5), -5.75, Some(&before)).is_none());
    assert!(frame(&body(false, true, 0.5), -5.75, Some(&before)).is_none());
}

#[test]
#[ignore = "manual release benchmark"]
fn profile_retained_scroll_body_validation() {
    use crate::renderer::scroll_reuse::ScrollFrame;
    use peniko::{BlendMode, Color, Fill};
    use std::{hint::black_box, time::Instant};

    let mut row = Scene::new();
    let clip = Rect::new(20., 24., 180., 44.);
    row.push_layer(BlendMode::default(), 0.75, Affine::IDENTITY, &clip, None);
    row.fill(Fill::NonZero, Affine::IDENTITY, Color::BLACK, None, &clip);
    row.pop_layer();
    for count in [56, 2048] {
        let mut body = Scene::new();
        for index in 0..count {
            body.append_cached_scene(row.clone(), Affine::translate((0., f64::from(index) * 24.)));
        }
        let old = scroll(&body, 0.);
        let next = scroll(&body, -6.);
        let size = [256, 240];
        let before = ScrollFrame::new(&old, size, [1.; 4], None, None).unwrap();
        for previous in [None, Some(&before), Some(&before), None] {
            let mut timings = Vec::new();
            for _ in 0..30 {
                let start = Instant::now();
                for _ in 0..512 {
                    let frame = ScrollFrame::new(
                        black_box(&next),
                        size,
                        [1.; 4],
                        None,
                        black_box(previous),
                    )
                    .unwrap();
                    black_box(frame);
                }
                timings.push(start.elapsed().as_secs_f64() * 1e6 / 512.);
            }
            timings.sort_by(f64::total_cmp);
            eprintln!(
                "{count} rows, reuse={} p50={:.3} µs",
                previous.is_some(),
                timings[15]
            );
        }
    }
}

#[test]
#[ignore = "requires a GPU adapter"]
fn scroll_reuse_uses_only_submitted_pixels_and_matches_replay() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    renderer.scroll_reuse.enabled = true;
    let size = [256, 240];
    let background = [1.; 4];
    let mut content = Scene::new();
    for row in 0..18 {
        let y = f64::from(row) * 18. + 22.;
        content.fill(
            peniko::Fill::NonZero,
            Affine::IDENTITY,
            peniko::Color::from_rgba8(12, 42, 99 + row, 210),
            None,
            &Rect::new(12., y, 241., y + 15.).to_rounded_rect(3.),
        );
    }

    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let mut verify = |renderer: &mut Renderer, scene: &Scene, shifted: bool| {
        let plan = renderer
            .plan_scene_frame(scene, size, background, true)
            .unwrap();
        assert_eq!(plan.shift.is_some(), shifted);
        let encoder = renderer.encode_scene_plan(plan).unwrap();
        let actual = renderer.read_frame(encoder, size).unwrap();
        let expected = reference
            .render_scene(scene, size, background, false)
            .unwrap();
        assert!(actual == expected);
    };

    let sidebar = Rect::new(0., 0., 4., 12.);
    let with_sidebar = |offset, retained| scroll_with_sidebar(&content, offset, sidebar, retained);
    let first = with_sidebar(-0.25, true);
    verify(&mut renderer, &first, false);
    let shifted = with_sidebar(-6.25, false);
    verify(&mut renderer, &shifted, true);
    verify(&mut renderer, &with_sidebar(-3.25, true), true);
    verify(&mut renderer, &with_sidebar(-3.5, true), false);

    let baseline = renderer.read_retained_rgba().unwrap().unwrap().1;
    let pending = renderer
        .plan_scene_frame(&with_sidebar(-6.5, true), size, background, true)
        .unwrap();
    assert!(pending.shift.is_some());
    let pending = renderer.encode_scene_plan(pending).unwrap();
    assert!(renderer.read_retained_rgba().unwrap().unwrap().1 == baseline);
    assert!(renderer.scroll_reuse.pending.is_some());
    assert!(renderer.scroll_reuse.submitted.is_none());
    drop(pending);
    renderer.invalidate_scene_damage();
    verify(&mut renderer, &scroll(&content, -12.5), false);

    let mut sibling = scroll(&content, -16.5);
    sibling.fill(
        peniko::Fill::NonZero,
        Affine::IDENTITY,
        peniko::Color::BLACK,
        None,
        &Rect::new(8., 40., 24., 60.),
    );
    verify(&mut renderer, &sibling, false);
    verify(&mut renderer, &scroll(&content, -20.5), false);

    content.fill(
        peniko::Fill::NonZero,
        Affine::IDENTITY,
        peniko::Color::BLACK,
        None,
        &Rect::new(20., 80., 80., 84.),
    );
    verify(&mut renderer, &scroll(&content, -24.5), false);
    verify(&mut renderer, &scroll(&content, -28.5), true);
}

pub(crate) struct HorizontalCards {
    pub(crate) direction: plico::Direction,
    pub(crate) vertical: bool,
}

impl plico_tree::TreeView for HorizontalCards {
    fn show(&mut self, ui: &mut plico_tree::Ui<'_>) {
        use plico_tree::{prelude::*, widgets::ScrollAxis};

        let viewport = scroll()
            .axis(ScrollAxis::Horizontal)
            .direction(self.direction)
            .size(240., 208.)
            .background(Color::Literal(0xeff3f7));
        let (viewport, height) = if self.vertical {
            (viewport.both_axes(), 420.)
        } else {
            (viewport, 195.)
        };
        viewport.show(ui, |ui| {
            row()
                .size(492., height)
                .direction(self.direction)
                .shrink(0.)
                .gap(4.)
                .show(ui, |ui| {
                    for index in 0..20 {
                        box_()
                            .key(index)
                            .size(20., height - 7. - (index % 5) as f32 * 20.)
                            .shrink(0.)
                            .radius(3.)
                            .background(Color::Literal(0x184680 + index))
                            .show(ui);
                    }
                });
        });
    }
}

#[test]
#[ignore = "requires a GPU adapter"]
fn horizontal_layout_scroll_reuse_matches_replay_with_overlay() {
    check_layout_scroll_reuse_with_overlay(false);
}

#[test]
#[ignore = "requires a GPU adapter"]
fn diagonal_layout_scroll_reuse_matches_replay_with_both_overlays() {
    check_layout_scroll_reuse_with_overlay(true);
}

fn check_layout_scroll_reuse_with_overlay(vertical: bool) {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    renderer.scroll_reuse.enabled = true;
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let logical = (240, 208);
    let background = [1.; 4];
    for direction in [plico::Direction::Ltr, plico::Direction::Rtl] {
        let sign = if direction == plico::Direction::Ltr {
            1.
        } else {
            -1.
        };
        for scale in [1., 1.25, 2.] {
            let size = [
                (f64::from(logical.0) * scale) as u32,
                (f64::from(logical.1) * scale) as u32,
            ];
            let mut source = plico_tree::TreeSource::new(HorizontalCards {
                direction,
                vertical,
            });
            let mut text = TextContext::new();
            let mut scene = Scene::new();
            let mut shifted = 0;
            renderer.invalidate_scene_damage();
            for delta in [0., 4., 4., 4., 4., -4., -4., 0.25, 4.] {
                if delta != 0. {
                    let UiEvent::Wheel(mut event) = wheel(0.) else {
                        unreachable!()
                    };
                    event.delta_x = sign * delta;
                    if vertical {
                        event.delta_y = delta;
                    }
                    assert!(source.handle_event(UiEvent::Wheel(event)).handled);
                }
                source
                    .render_frame(&mut scene, &mut text, logical, scale)
                    .unwrap();
                let hint = scene
                    .project_scroll_paint()
                    .and_then(|scene| scene.scroll_paint())
                    .expect("Tree scroll paint span");
                let plan = renderer
                    .plan_scene_frame(&scene, size, background, true)
                    .unwrap();
                let did_shift = plan.shift.is_some();
                if did_shift {
                    assert_eq!(hint.close - hint.horizontal_overlay, 1);
                    assert_eq!(
                        hint.horizontal_overlay - hint.overlay,
                        usize::from(vertical)
                    );
                    shifted += 1;
                }
                if delta == 0.25 {
                    assert!(!did_shift, "fractional pixels require replay");
                }
                let encoder = renderer.encode_scene_plan(plan).unwrap();
                let actual = renderer.read_frame(encoder, size).unwrap();
                let expected = reference
                    .render_scene(&scene, size, background, false)
                    .unwrap();
                assert!(
                    actual == expected,
                    "{direction:?}, scale {scale}, offset {:?}, shift {did_shift}",
                    hint.offset
                );
            }
            assert!(shifted > 0, "{direction:?} at {scale}× reused no frames");
            eprintln!(
                "{direction:?} vertical={vertical} scale={scale} reused {shifted}/8 wheel updates"
            );
        }
    }
}

#[test]
fn scroll_reuse_requires_integral_displacement_and_the_same_body() {
    use crate::renderer::scroll_reuse::ScrollFrame;

    let mut body = Scene::new();
    body.fill(
        peniko::Fill::NonZero,
        Affine::IDENTITY,
        peniko::Color::BLACK,
        None,
        &Rect::new(12., 20., 90., 84.),
    );
    let frame = |content: &Scene, x, y| {
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(8., 16., 248., 224.));
        scene.append_cached_scene(content.clone(), Affine::translate((x, y)));
        scene.pop_layer();
        ScrollFrame::new(&scene, [256, 240], [1.; 4], None, None).unwrap()
    };
    let previous = frame(&body, 0.25, 0.);
    let shift = frame(&body, -5.75, 0.).shift_from(&previous).unwrap();
    assert_eq!(shift.repaint_regions(), vec![[242, 16, 6, 208]]);
    let shift = frame(&body, 6.25, 0.).shift_from(&previous).unwrap();
    assert_eq!(shift.repaint_regions(), vec![[8, 16, 6, 208]]);
    let shift = frame(&body, -5.75, 4.).shift_from(&previous).unwrap();
    assert_eq!(
        shift.repaint_regions(),
        vec![[242, 16, 6, 208], [8, 16, 234, 4]]
    );
    assert!(frame(&body, -5.75, 1.5).shift_from(&previous).is_none());
    assert!(frame(&body, -6., 0.).shift_from(&previous).is_none());
    body.fill(
        peniko::Fill::NonZero,
        Affine::IDENTITY,
        peniko::Color::BLACK,
        None,
        &Rect::new(100., 20., 110., 80.),
    );
    assert!(frame(&body, -5.75, 0.).shift_from(&previous).is_none());
}
