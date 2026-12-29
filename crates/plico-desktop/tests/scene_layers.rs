use plico_tree::testing::prelude::*;

struct Layers {
    changed: bool,
}

impl TreeView for Layers {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            column().size(300., 200.).clip(true).opacity(0.8).show(ui, |ui| {
                row().size(200., 60.).clip(true).opacity(0.7)
                    .background(if self.changed { Color::Accent } else { Color::Panel }).child(text("Nested text"))
                    .show(ui);
                text("Sibling inside outer clip").show(ui);
            });
            text("Outside both clips").show(ui);
        });
    }
}

#[test]
fn scene_rebuilds_preserve_nested_layers_and_siblings() {
    const SIZE: (u32, u32) = (480, 360);
    let mut source = TreeSource::new(Layers { changed: false });
    let mut text = TextContext::new();
    let mut rebuilt = Scene::new();
    draw_frame(&mut source, &mut rebuilt, &mut text, SIZE, 1.);
    let before =
        plico_shell::renderer::render_to_image(&rebuilt, SIZE.0, SIZE.1, source.base_color())
            .unwrap();
    for scale in [1., 2., 2., 1.] {
        source.update(|view| view.changed = !view.changed);
        draw_frame(&mut source, &mut rebuilt, &mut text, SIZE, scale);
        assert!(source.tree.last_paint_runs() > 0);

        let mut reference = Scene::new();
        TreeSource::new(Layers {
            changed: source.view().changed,
        })
        .render_frame(&mut reference, &mut TextContext::new(), SIZE, scale)
        .unwrap();
        let topology = |scene: &Scene| {
            scene
                .flattened()
                .commands
                .iter()
                .map(std::mem::discriminant)
                .collect::<Vec<_>>()
        };
        assert_eq!(topology(&rebuilt), topology(&reference));
        let (width, height) = (
            (SIZE.0 as f64 * scale) as u32,
            (SIZE.1 as f64 * scale) as u32,
        );
        let render = |scene: &Scene| {
            plico_shell::renderer::render_to_image(scene, width, height, source.base_color())
                .unwrap()
        };
        assert_eq!(render(&rebuilt).as_raw(), render(&reference).as_raw());
    }
    let after =
        plico_shell::renderer::render_to_image(&rebuilt, SIZE.0, SIZE.1, source.base_color())
            .unwrap();
    assert_eq!(after.as_raw(), before.as_raw());
}

#[test]
fn unchanged_backdrop_samples_the_updated_prefix() {
    #[rustfmt::skip]
    fn show(changed: &mut bool, ui: &mut Ui<'_>) {
        column().square(200.).show(ui, |ui| {
            box_().absolute(0., 0.).size(68., 90.).background(if *changed { Color::Accent } else { Color::Panel })
                .show(ui);
            backdrop_blur(BackdropBlur {
                radius: 8.,
                tint: Color::Surface,
                tint_opacity: 0.,
            }).absolute(30., 20.).size(100., 40.).show(ui).unwrap();
            row().absolute(40., 28.).child(text("Glass")).show(ui);
        });
    }

    let mut source = TreeSource::new(TestState::new(false, show));
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    draw_frame(&mut source, &mut scene, &mut text, (200, 200), 1.);
    let before = scene.clone();
    source.update(|view| view.model = true);
    draw_frame(&mut source, &mut scene, &mut text, (200, 200), 1.);
    assert_eq!(source.tree.last_layout_runs(), 0);
    let mut full = Scene::new();
    TreeSource::new(TestState::new(true, show))
        .render_frame(&mut full, &mut TextContext::new(), (200, 200), 1.)
        .unwrap();
    let render = |scene: &Scene| {
        plico_shell::renderer::render_to_image(scene, 200, 200, source.base_color()).unwrap()
    };
    let actual = render(&scene);
    assert_eq!(actual.as_raw(), render(&full).as_raw());
    assert_ne!(actual.get_pixel(70, 45), render(&before).get_pixel(70, 45));
}
