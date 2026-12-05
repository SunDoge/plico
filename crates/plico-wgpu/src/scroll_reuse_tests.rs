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

impl plico_runtime::HostView for ScrollingCards {
    fn show(&mut self, cx: &mut plico::UiContext) {
        use plico::prelude::*;

        let _ = column(cx)
            .width(240.)
            .height(208.)
            .background(Color::Literal(0xeff3f7))
            .scroll_y(true)
            .children(|cx| {
                let _ = column(cx).height(440.).shrink(0.).gap(4.).children(|cx| {
                    for index in 0..20 {
                        let _ = row(cx)
                            .width(230.)
                            .height(18.)
                            .shrink(0.)
                            .radius(3.)
                            .background(Color::Literal(0x184680 + index))
                            .end();
                    }
                });
            });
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
        let mut source = plico_runtime::Source::new(ScrollingCards);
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
            let hint = scene.scroll_paint().expect("ordinary scroll paint span");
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
                hint.offset
            );
        }
        eprintln!("layout scroll scale={scale} reused {shifted}/8 wheel updates with overlay");
        assert!(
            shifted > 0,
            "ordinary scrolling never reused pixels at {scale}×"
        );
    }
}

fn scroll(content: &Scene, offset: f64) -> Scene {
    let mut scene = Scene::new();
    scene.push_clip_layer(Affine::IDENTITY, &Rect::new(8., 16., 248., 224.));
    scene.append_cached_scene(content.clone(), Affine::translate((0., offset)));
    scene.pop_layer();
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
    let frame = |offset, sidebar: Rect| {
        let mut scene = scroll(&rows, offset);
        let mut fragment = Scene::new();
        fragment.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::BLACK,
            None,
            &sidebar,
        );
        scene.append_cached_scene(fragment, Affine::IDENTITY);
        ScrollFrame::new(&scene, [256, 240], [1.; 4])
    };
    let clear_sidebar = Rect::new(0., 0., 4., 12.);
    let previous = frame(0., clear_sidebar).unwrap();
    assert!(
        frame(-6., clear_sidebar)
            .unwrap()
            .shift_from(&previous)
            .is_some()
    );
    assert!(frame(-6., Rect::new(0., 0., 128., 128.)).is_none());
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
    let frame = |body: &Scene, offset| ScrollFrame::new(&scroll(body, offset), [256, 240], [1.; 4]);
    let content = body(false, false, 0.5);
    let before = frame(&content, 0.25).unwrap();
    assert!(
        frame(&content, -5.75)
            .unwrap()
            .shift_from(&before)
            .is_some()
    );
    assert!(frame(&content, -6.).unwrap().shift_from(&before).is_none());
    assert!(
        frame(&body(false, false, 0.7), -5.75)
            .unwrap()
            .shift_from(&before)
            .is_none()
    );
    assert!(frame(&body(true, false, 0.5), -5.75).is_none());
    assert!(frame(&body(false, true, 0.5), -5.75).is_none());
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

    let first = scroll(&content, -0.25);
    verify(&mut renderer, &first, false);
    let shifted = scroll(&content, -6.25);
    verify(&mut renderer, &shifted, true);
    verify(&mut renderer, &scroll(&content, -3.25), true);
    verify(&mut renderer, &scroll(&content, -3.5), false);

    let baseline = renderer.read_retained_rgba().unwrap().unwrap().1;
    let pending = renderer
        .plan_scene_frame(&scroll(&content, -6.5), size, background, true)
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
