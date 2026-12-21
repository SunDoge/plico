use crate::render_fixture::{render_against, render_full};
use kurbo::Affine;
use peniko::Color as PaintColor;
use plico_renderer::testing::draw_frame;
use plico_renderer::{FrameSource, Scene};
use plico_wgpu::Renderer;

#[plico_test::gpu]
fn opaque_viewport_fill_folds_into_full_and_partial_clears(
    mut renderer: Renderer,
    mut reference: Renderer,
) {
    reference.force_general_pipelines(true);

    let size = [96, 80];
    let clear = [0.2, 0.5, 0.7, 0.];
    let solid = PaintColor::from_rgba8(19, 61, 113, 255);
    let replacement = PaintColor::from_rgba8(71, 85, 101, 255);
    let translucent = PaintColor::from_rgba8(19, 61, 113, 128);
    let mut previous = Vec::new();
    for (x, left, color, partial, folded) in [
        (8., 0., solid, false, true),
        (42., 0., solid, true, true),
        (42., 0., replacement, true, true),
        (42., 2., replacement, false, false),
        (42., 0., translucent, false, false),
    ] {
        let mut scene = Scene::new();
        scene.fill_shape(color, &kurbo::Rect::new(left, 0., 96., 80.));
        scene.fill_shape(
            PaintColor::from_rgba8(244, 123, 255, 110),
            &kurbo::Rect::new(x, 20., x + 12., 32.),
        );
        let frame = renderer.render_scene(&scene, size, clear, partial).unwrap();
        let expected = render_against(&mut reference, &scene, size, clear);
        assert_ne!(frame, previous);
        assert_eq!(frame, expected);
        let stats = renderer.batch_stats();
        assert_eq!(stats.instances, 2 - u64::from(folded));
        if partial && color == solid {
            assert!(
                stats.clears > 0,
                "the moved fill must use the partial clear"
            );
        }
        previous = frame;
    }
}

#[plico_test::gpu]
fn styled_boxes_keep_fractional_translation_after_layout_snapping() {
    use plico_tree::prelude::*;

    struct Cards(f32);
    impl TreeView for Cards {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().translate(self.0, 0.).show(ui, |ui| {
                box_()
                    .absolute(8., 8.)
                    .size(20., 16.)
                    .radius(5.)
                    .background(Color::Literal(0xffffff))
                    .elevation(plico::Elevation {
                        ambient: None,
                        contact: Some(plico::BoxShadow {
                            offset_x: 0.,
                            offset_y: 1.,
                            blur: 2.,
                            spread: 0.,
                            color: Color::Literal(0x00ff00),
                            opacity: 1.,
                        }),
                    })
                    .show(ui);
                box_()
                    .absolute(8., 32.)
                    .size(20., 16.)
                    .radius(5.)
                    .corner_smoothing(0.)
                    .background(Color::Literal(0x0000ff))
                    .border(1., Color::Literal(0xffffff))
                    .show(ui);
            });
        }
    }

    let mut source = TreeSource::new(Cards(0.));
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut text = plico_renderer::TextContext::new();
    let mut scene = Scene::new();
    let mut sample = |offset| {
        source.update(|view| view.0 = offset);
        draw_frame(&mut source, &mut scene, &mut text, (64, 64), 1.25);
        render_full(&mut renderer, &scene, [80, 80])
    };
    let initial = sample(0.);
    let first = sample(0.1);
    let second = sample(0.3);
    for (x, y, channel) in [(10, 20, 0), (8, 20, 0), (10, 50, 0), (11, 50, 0)] {
        let index = (y * 80 + x) * 4 + channel;
        assert_ne!(
            first[index], second[index],
            "pixel ({x}, {y}), channel {channel}"
        );
    }
    assert_eq!(sample(0.), initial);
}

#[plico_test::gpu]
fn animated_switch_keeps_its_thumb_off_the_image_pipeline() {
    use plico_tree::prelude::*;

    struct Toggle(bool);
    impl TreeView for Toggle {
        fn show(&mut self, ui: &mut Ui<'_>) {
            switch("Toggle", &mut self.0).indicator_only().show(ui);
        }
    }
    let mut ui =
        plico_tree::TreeTester::with_viewport(Toggle(false), plico_tree::Size::new(64., 40.));
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut sample = |scene: &Scene| {
        let pixels = render_full(&mut renderer, scene, [64, 40]);
        assert_eq!(renderer.batch_stats().image_draw_calls, 0);
        pixels
    };
    let off = sample(&ui.scene);
    ui.source.update(|toggle| toggle.0 = true);
    ui.frame();
    ui.advance(std::time::Duration::from_millis(35));
    let moving = sample(&ui.scene);
    ui.advance(std::time::Duration::from_millis(105));
    let on = sample(&ui.scene);
    assert!(off != moving && moving != on && off != on);
}

#[plico_test::gpu]
fn checkbox_fade_reuses_face_and_rim_without_uploading_new_pixels() {
    use plico_tree::prelude::*;
    use std::time::Duration;

    struct Choice(bool);
    impl TreeView for Choice {
        fn show(&mut self, ui: &mut Ui<'_>) {
            checkbox("Choice", &mut self.0).indicator_only().show(ui);
        }
    }
    fn contours(scene: &Scene) -> Vec<&[kurbo::PathEl]> {
        scene
            .commands
            .iter()
            .filter_map(|cmd| match cmd {
                plico_renderer::PaintCommand::Fill { shape, .. } => shape.recorded_path_elements(),
                _ => None,
            })
            .collect()
    }

    let mut ui =
        plico_tree::TreeTester::with_viewport(Choice(false), plico_tree::Size::new(64., 40.));
    ui.source.update(|v| v.0 = true);
    ui.frame();
    ui.advance(Duration::from_millis(30));
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let first = ui.scene.flattened();
    let pixels = render_full(&mut renderer, &first, [64, 40]);
    let uploaded = renderer.image_upload_bytes();
    ui.advance(Duration::from_millis(30));
    let second = ui.scene.flattened();
    let a = contours(&first);
    let b = contours(&second);
    assert_eq!(a.len(), 2);
    assert_eq!(b.len(), 2);
    assert!(a.into_iter().zip(b).all(|(a, b)| std::ptr::eq(a, b)));
    assert!(render_full(&mut renderer, &second, [64, 40]) != pixels);
    assert_eq!(renderer.image_upload_bytes(), uploaded);
}

#[plico_test::gpu]
fn fractional_rounded_fills_move_between_pixel_boundaries(mut renderer: Renderer) {
    let mut render = |x, fractional| {
        let face = kurbo::RoundedRect::new(x, 7., x + 12., 19., 6.);
        let mut scene = Scene::new();
        if fractional {
            scene.fill_fractional_rounded_rect(Affine::IDENTITY, face, PaintColor::WHITE);
        } else {
            scene.fill_shape(PaintColor::WHITE, &face);
        }
        render_full(&mut renderer, &scene, [32, 32])
    };
    assert_eq!(render(8.125, false), render(8.375, false));
    assert_ne!(render(8.125, true), render(8.375, true));
}

#[plico_test::gpu]
fn fractional_dpi_checkbox_rim_snaps_to_one_physical_pixel() {
    let mut scene = Scene::new();
    scene.stroke(
        &kurbo::Stroke::new(1.),
        Affine::translate((4.375, 4.375)) * Affine::scale(1.25),
        PaintColor::from_rgba8(255, 255, 255, 255),
        None,
        &kurbo::RoundedRect::new(0.5, 0.5, 15.5, 15.5, 3.5),
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let pixels = render_full(&mut renderer, &scene, [32, 32]);
    let alpha = |x: usize, y: usize| pixels[(y * 32 + x) * 4 + 3];
    // The physical outer rectangle snaps to [4, 24) on both axes. Sample
    // perpendicular to each straight edge, clear on either side of the rim.
    for along in 10..18 {
        for (cross, expected) in [(3, 0), (4, 255), (5, 0), (22, 0), (23, 255), (24, 0)] {
            assert_eq!(
                alpha(along, cross),
                expected,
                "horizontal rim at {along},{cross}"
            );
            assert_eq!(
                alpha(cross, along),
                expected,
                "vertical rim at {cross},{along}"
            );
        }
    }
}

#[plico_test::gpu]
fn checkbox_click_preserves_four_edges_and_draws_both_check_strokes() {
    use plico_renderer::{SemanticAction, SemanticRole, TextContext};
    use plico_tree::prelude::*;
    use std::time::Duration;

    struct Choice(bool);
    impl TreeView for Choice {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column()
                .align(Align::Start)
                .padding_top(8.)
                .padding_left(8.)
                .show(ui, |ui| {
                    checkbox("Choice", &mut self.0).show(ui);
                });
        }

        fn theme(&self) -> Theme {
            Theme {
                accent: 0x0000ff,
                on_accent: 0x00ff00,
                foreground: 0,
                border: 0,
                ..Theme::light()
            }
        }
    }

    let clock = plico::VirtualClock::default();
    let mut source = TreeSource::with_clock(Choice(false), clock.clone());
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let mut render = |source: &mut TreeSource<Choice>| {
        draw_frame(source, &mut scene, &mut text, (96, 48), 1.25);
        render_full(&mut renderer, &scene, [120, 60])
    };
    render(&mut source);
    let target = source
        .semantics()
        .expect_node(SemanticRole::CheckBox, "Choice")
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Focus { target }));
    let off = render(&mut source);
    assert!(source.handle_semantic_action(SemanticAction::Click { target }));
    render(&mut source);
    clock.advance(Duration::from_millis(40)).unwrap();
    let fading = render(&mut source);
    clock.advance(Duration::from_millis(210)).unwrap();
    let on = render(&mut source);
    assert!(source.view().0);

    // Only the checked face is blue. Locate it independently of platform text metrics.
    let mut left = usize::MAX;
    let mut top = usize::MAX;
    for (i, pixel) in on.as_chunks::<4>().0.iter().copied().enumerate() {
        if pixel == [0, 0, 255, 255] {
            left = left.min(i % 120);
            top = top.min(i / 120);
        }
    }
    assert!(left < 101 && top < 41, "missing checked face: {left},{top}");
    let pixel = |frame: &[u8], x, y| -> [u8; 4] {
        let index: usize = ((top + y) * 120 + left + x) * 4;
        frame[index..index + 4].try_into().unwrap()
    };
    // Default face is 16 DIP, or 20 physical pixels at this scale.
    for along in 6..14 {
        for (x, y) in [(0, along), (19, along), (along, 0), (along, 19)] {
            assert_eq!(pixel(&off, x, y), [0, 0, 0, 255], "unchecked rim {x},{y}");
            assert_eq!(pixel(&on, x, y), [0, 0, 255, 255], "checked rim {x},{y}");
        }
    }
    let contrast = |frame: &[u8]| pixel(frame, 7, 6)[2].saturating_sub(pixel(frame, 8, 13)[2]);
    assert_eq!(contrast(&off), 0);
    assert!(
        contrast(&fading) > 0 && contrast(&fading) < contrast(&on),
        "check must fade in"
    );
    for (x, y) in [(5, 11), (8, 13), (14, 7)] {
        assert!(pixel(&on, x, y)[1] > 128, "missing check stroke at {x},{y}");
    }
    assert_eq!(
        pixel(&on, 7, 6),
        [0, 0, 255, 255],
        "mark filled the upper interior"
    );
    assert!(source.handle_semantic_action(SemanticAction::Click { target }));
    render(&mut source);
    clock.advance(Duration::from_millis(250)).unwrap();
    assert!(render(&mut source) == off, "unchecking left stale pixels");
}

#[plico_test::gpu]
fn capsule_edges_match_pixel_area_at_rest_and_in_motion(mut renderer: Renderer) {
    // Compare the rendered alpha with a dense subpixel reference, including
    // the joins, both orientations, and a circle (zero-length segment).
    let size = [88, 88];
    let mut worst = 0;
    for (width, height, offset) in [(68., 40., 0.), (18., 61., 0.25), (24., 24., 0.375)] {
        let origin = 4. + offset;
        let rect = kurbo::Rect::new(origin, origin, origin + width, origin + height);
        let r = width.min(height) * 0.5;
        let mut scene = Scene::new();
        scene.fill_fractional_rounded_rect(
            Affine::IDENTITY,
            rect.to_rounded_rect(r),
            PaintColor::WHITE,
        );
        let pixels = render_full(&mut renderer, &scene, size);
        let inside = |x: f64, y: f64| {
            let dx = (x - x.clamp(rect.x0 + r, rect.x1 - r)).abs();
            let dy = (y - y.clamp(rect.y0 + r, rect.y1 - r)).abs();
            dx * dx + dy * dy <= r * r
        };
        for y in 0..size[1] {
            for x in 0..size[0] {
                let alpha = pixels[((y * size[0] + x) * 4 + 3) as usize];
                let (x, y) = (f64::from(x), f64::from(y));
                let corners = [
                    inside(x, y),
                    inside(x + 1., y),
                    inside(x, y + 1.),
                    inside(x + 1., y + 1.),
                ];
                if corners.iter().all(|&v| v == corners[0]) {
                    assert_eq!(alpha, if corners[0] { 255 } else { 0 });
                    continue;
                }
                let mut count = 0;
                for i in 0..64 {
                    for j in 0..64 {
                        count += i32::from(inside(
                            x + (i as f64 + 0.5) / 64.,
                            y + (j as f64 + 0.5) / 64.,
                        ));
                    }
                }
                let reference = ((count * 255 + 2048) / 4096) as u8;
                worst = worst.max(alpha.abs_diff(reference));
            }
        }
    }
    assert!(worst <= 4, "maximum capsule alpha error: {worst}/255");
}
