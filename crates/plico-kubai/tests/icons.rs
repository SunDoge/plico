use plico_kubai::{duotone, icon as kubai, layered, line};
use plico_renderer::SvgDocument;
use plico_tree::testing::prelude::*;

fn artwork(t: &TreeTester<impl TreeView>) -> SvgDocument {
    let docs = t.scene.collect_commands(|command| match command {
        PaintCommand::Svg { document, .. } => Some(document.clone()),
        _ => None,
    });
    assert_eq!(docs.len(), 1);
    docs.into_iter().next().unwrap()
}

fn markup(t: &TreeTester<impl TreeView>) -> String {
    artwork(t).0.to_string(&Default::default())
}

#[test]
fn hover_repaints_without_redeclaration_or_relayout_and_returns_to_idle() {
    let mut t = TreeTester::render_with((32., 32.), 0, |shows, ui| {
        *shows += 1;
        kubai(layered::folder()).aria_label("Folder").show(ui);
    });
    assert_eq!(t.find("Folder").unwrap().role, SemanticRole::Image);
    let resting = markup(&t);
    assert!(!t.frame_pending());
    t.move_pointer(12., 12.);
    assert!(t.frame_pending());
    let shows = t.view().model;
    t.advance(Duration::from_millis(125));
    assert_eq!(t.source.tree.last_layout_runs(), 0);
    assert_eq!(t.view().model, shows);
    let partial = markup(&t);
    assert_ne!(partial, resting);

    // Interrupt before the forward animation completes.
    t.move_pointer(60., 60.);
    assert_eq!(markup(&t), partial);
    assert!(t.settle_for(35, Duration::from_millis(16)));
    assert_eq!(markup(&t), resting);
    let document = artwork(&t);
    t.update(|_| {});
    assert_eq!(artwork(&t), document);
    assert!(!t.frame_pending());
}

#[test]
fn controlled_hover_and_toggle_respect_reduced_motion() {
    let mut t = TreeTester::render_with((24., 24.), true, |saved, ui| {
        kubai(layered::bookmark())
            .selected(*saved)
            .hovered(false)
            .show(ui);
    });
    let on = markup(&t);
    assert!(!t.frame_pending());
    t.move_pointer(12., 12.);
    assert!(!t.frame_pending());
    t.set_model(false);
    assert!(t.frame_pending());
    t.advance(Duration::from_millis(100));
    let transition = markup(&t);
    assert_ne!(transition, on);
    t.send_event(UiEvent::WindowMetrics(
        WindowMetrics::default().with_reduced_motion(true),
    ));
    assert!(!t.frame_pending());
    assert_ne!(markup(&t), transition);
    assert_ne!(markup(&t), on);
    t.set_model(true);
    assert_eq!(markup(&t), on);
    assert!(!t.frame_pending());
}

#[test]
fn line_style_changes_reuse_layout_and_replacing_a_source_resets_motion() {
    let mut t = TreeTester::render_with(
        (24., 24.),
        (line::folder(), line::Variant::Outline),
        |(icon, variant), ui| {
            kubai(*icon).variant(*variant).stroke_width(1.5).show(ui);
        },
    );
    let outline = markup(&t);
    t.set_model((line::folder(), line::Variant::Fill));
    assert_ne!(markup(&t), outline);
    assert_eq!(t.source.tree.last_layout_runs(), 0);
    t.move_pointer(12., 12.);
    t.advance(Duration::from_millis(75));
    assert!(t.frame_pending());
    t.set_model((line::bell(), line::Variant::Outline));
    assert_ne!(markup(&t), outline);
    t.move_pointer(80., 80.);
    assert!(t.settle_for(100, Duration::from_millis(20)));
    t.set_model((line::folder(), line::Variant::Outline));
    assert_eq!(markup(&t), outline);
}

#[test]
fn duotone_can_be_driven_by_its_parent() {
    let mut t = TreeTester::render_with((24., 24.), false, |hover, ui| {
        kubai(duotone::folder())
            .hovered(*hover)
            .color(Color::Accent)
            .show(ui);
    });
    let resting = markup(&t);
    t.set_model(true);
    t.advance(Duration::from_millis(130));
    assert_ne!(markup(&t), resting);
    t.set_model(false);
    assert!(t.settle_for(100, Duration::from_millis(20)));
    assert_eq!(markup(&t), resting);
}

#[test]
fn white_ink_keeps_distinct_secondary_layers_on_colored_surfaces() {
    use resvg::tiny_skia::{Pixmap, Transform};

    fn check(document: SvgDocument, secondary: u8) {
        let mut image = Pixmap::new(96, 96).unwrap();
        let scale = image.width() as f32 / document.0.size().width();
        document.render(Transform::from_scale(scale, scale), &mut image.as_mut());
        // A flat region, not just a handful of antialiased edge pixels.
        for alpha in [255, secondary] {
            let pixels = image
                .pixels()
                .iter()
                .filter(|p| {
                    p.alpha() == alpha
                        && p.red() == alpha
                        && p.green() == alpha
                        && p.blue() == alpha
                })
                .count();
            assert!(pixels > 80, "only {pixels} pixels at alpha {alpha}");
        }
    }

    const WHITE: Color = Color::Literal(0xffffff);
    let grid = TreeTester::render_with((24., 24.), (), |_, ui| {
        kubai(duotone::layout_grid()).color(WHITE).show(ui);
    });
    check(artwork(&grid), 102);
    for (variant, alpha) in [
        (line::Variant::LineDuo, 107),
        (line::Variant::SolidTint, 51),
    ] {
        let folder = TreeTester::render_with((24., 24.), variant, |variant, ui| {
            kubai(line::folder())
                .variant(*variant)
                .color(WHITE)
                .show(ui);
        });
        check(artwork(&folder), alpha);
    }
}

#[test]
fn layered_shadow_is_outside_layout_and_semantic_badge_uses_its_own_tone() {
    let [r, g, b] = layered::folder_plus().tone().expect("colored plus badge");
    let mut t = TreeTester::render_with((31., 31.), None, |badge, ui| {
        let icon = kubai(layered::folder_plus())
            .square(31.)
            .aria_label("New folder");
        match *badge {
            Some(color) => icon.badge_color(color),
            None => icon.semantic_badge(),
        }
        .show(ui);
    });
    assert_eq!(t.find("New folder").unwrap().bounds, [0., 0., 31., 31.]);
    let transforms = t.scene.collect_commands(|command| match command {
        PaintCommand::Svg { transform, .. } => Some(transform.as_coeffs()),
        _ => None,
    });
    let [transform] = transforms.as_slice() else {
        panic!("expected just the layered icon");
    };
    for (actual, expected) in transform.iter().zip([1., 0., 0., 1., -2.5, -2.5]) {
        assert!((actual - expected).abs() < 1e-5);
    }
    let semantic = markup(&t);
    t.set_model(Some(Color::Literal(u32::from_be_bytes([0, r, g, b]))));
    assert_eq!(markup(&t), semantic);
    t.set_model(Some(Color::Literal(0x123456)));
    assert_ne!(markup(&t), semantic);
}

#[test]
fn layered_filters_preserve_strokes_badges_and_rims() {
    use resvg::tiny_skia::{Pixmap, Transform};
    // Mail has horizontal rules with zero geometric height. The badge and
    // slash are masks over an already-filtered group.
    for (source, side, variant) in [
        (layered::mail(), 24, layered::Variant::Color),
        (layered::folder_plus(), 48, layered::Variant::Soft),
        (layered::bell_off(), 36, layered::Variant::Color),
        (layered::modem(), 36, layered::Variant::Color),
        (layered::ladder(), 48, layered::Variant::Color),
        (layered::settings(), 96, layered::Variant::Color),
    ] {
        let mut t =
            TreeTester::render_with((24., 24.), (source, variant), |(source, variant), ui| {
                kubai(*source)
                    .variant(*variant)
                    .badge_color(Color::Literal(0xe44941))
                    .show(ui);
            });
        for time in [0, 25, 92, 500] {
            if time == 25 {
                t.move_pointer(12., 12.);
            }
            t.advance(Duration::from_millis(time));
            let document = artwork(&t);
            let scale = side as f32 / document.0.size().width();
            let transform = Transform::from_scale(scale, scale);
            let mut original = Pixmap::new(side, side).unwrap();
            let mut actual = original.clone();
            resvg::render(&document.0, transform, &mut original.as_mut());
            document.render(transform, &mut actual.as_mut());
            assert!(original.pixels().iter().any(|p| p.alpha() > 127));
            let error: usize = original
                .data()
                .iter()
                .zip(actual.data())
                .map(|(a, b)| usize::from(a.abs_diff(*b)))
                .sum();
            let mean = error as f64 / original.data().len() as f64;
            assert!(
                mean < 0.1,
                "side {side}, delta {time}ms, mean channel error {mean}"
            );
        }
    }
}

#[test]
#[ignore = "full Layered catalog, run in release mode when updating kubai-icons or resvg"]
fn compare_layered_catalog() {
    use resvg::{
        tiny_skia::{Pixmap, Transform},
        usvg,
    };
    let mut count = 0;
    let mut identical = 0;
    let mut worst_mean = 0_f64;
    let mut worst_channel = 0_u8;
    for (side, frame) in [(24, 0), (36, 3), (48, 8), (48, 17), (48, 55), (64, 11)] {
        let mut paint = layered::paint([63, 112, 247]);
        if matches!(frame, 0 | 55) {
            paint.variant = layered::Variant::Soft;
        }
        for &(name, make) in &layered::ALL {
            let svg = make().svg_at(f64::from(frame) * 1000. / 120., &paint);
            let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap();
            let scale = side as f32 / tree.size().width();
            let ts = Transform::from_scale(scale, scale);
            let mut reference = Pixmap::new(side, side).unwrap();
            let mut actual = reference.clone();
            resvg::render(&tree, ts, &mut reference.as_mut());
            SvgDocument::new(tree.into()).render(ts, &mut actual.as_mut());
            count += 1;
            if reference.data() == actual.data() {
                identical += 1;
                continue;
            }
            let errors = reference
                .data()
                .iter()
                .zip(actual.data())
                .map(|(a, b)| a.abs_diff(*b));
            worst_channel = worst_channel.max(errors.clone().max().unwrap());
            let mean = errors.map(f64::from).sum::<f64>() / actual.data().len() as f64;
            worst_mean = worst_mean.max(mean);
            assert!(
                mean < 0.1,
                "{name} at {side}px frame {frame}: mean channel error {mean}"
            );
        }
    }
    println!(
        "{identical}/{count} identical, worst mean {worst_mean:.5}, max channel error {worst_channel}"
    );
}
