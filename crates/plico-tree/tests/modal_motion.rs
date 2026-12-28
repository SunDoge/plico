use kurbo::Shape;
use peniko::Brush;
use plico_tree::testing::prelude::*;

struct Demo {
    open: bool,
    label: &'static str,
    builds: usize,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let response = modal("Project", self.open).show(ui, |ui| {
            self.builds += 1;
            text(self.label).color(Color::Literal(0xff0000)).show(ui);
            ui.local(
                || self.builds,
                |initial, ui| {
                    button(format!("Local {initial}")).show(ui);
                },
            );
        });
        if response.dismissed() {
            self.open = false;
        }
    }
}

fn tester() -> TreeTester<Demo> {
    TreeTester::with_viewport(
        Demo {
            open: true,
            label: "Original body",
            builds: 0,
        },
        (600., 500.),
    )
}

fn visual(ui: &TreeTester<impl TreeView>) -> Option<(f32, f64)> {
    let scene = ui.scene.flattened();
    let backdrop = scene.commands.iter().find_map(|command| match command {
        PaintCommand::Fill {
            brush: Brush::Solid(color),
            shape,
            ..
        } if shape.bounding_box().width() == 600.
            && shape.bounding_box().height() == 500.
            && color.components[..3] == [0., 0., 0.] =>
        {
            Some((color.components[3] / (110. / 255.)).min(1.))
        }
        _ => None,
    })?;
    let text_y = scene
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::GlyphRun {
                brush: Brush::Solid(color),
                transform,
                glyphs,
                ..
            } if color.components[0] > 0.99 && color.components[1] == 0. => {
                let glyph = glyphs.first()?;
                Some((*transform * kurbo::Point::new(f64::from(glyph.x), f64::from(glyph.y))).y)
            }
            _ => None,
        })
        .unwrap();
    Some((backdrop, text_y))
}

#[test]
fn animated_modal_samples_one_channel_and_freezes_then_reuses_the_content() {
    let mut ui = tester();
    assert!(ui.frame_pending());
    assert!(visual(&ui).is_none());
    let local = ui.expect("Local 1").id;
    let builds = ui.view().builds;
    let mut entrance = Vec::new();
    for ms in [16, 19, 35] {
        ui.advance(Duration::from_millis(ms));
        assert_eq!(ui.source.tree.last_layout_runs(), 0);
        entrance.push(visual(&ui).unwrap());
    }
    ui.advance(Duration::from_millis(70));
    let (opacity, resting_y) = visual(&ui).unwrap();
    assert_eq!(opacity, 1.);
    for (opacity, y) in entrance {
        assert!((0. ..1.).contains(&opacity));
        assert!((y - resting_y - f64::from(8. * (1. - opacity))).abs() < 0.001);
    }
    assert_eq!(ui.view().builds, builds);

    ui.update(|view| {
        view.open = false;
        view.label = "Fresh body";
    });
    assert_eq!(ui.view().builds, builds);
    assert!(ui.find("Original body").is_none());
    assert!(!ui.handle_action(SemanticAction::Click { target: local }));
    ui.advance(Duration::from_millis(70));
    let (halfway, y) = visual(&ui).unwrap();
    assert!((0. ..1.).contains(&halfway));
    assert!((y - resting_y - f64::from(8. * (1. - halfway))).abs() < 0.001);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.view().builds, builds);

    ui.update(|view| view.open = true);
    assert!((visual(&ui).unwrap().0 - halfway).abs() < 0.001);
    assert_eq!(ui.expect("Local 1").id, local);
    assert!(ui.find("Fresh body").is_some());
    ui.advance(Duration::from_millis(140));
    assert_eq!(visual(&ui).unwrap().0, 1.);
    ui.update(|view| view.open = false);
    ui.advance(Duration::from_millis(140));
    assert!(visual(&ui).is_none());
    assert!(!ui.frame_pending());
}

#[test]
fn reduced_motion_finishes_mount_and_exit_immediately() {
    let mut ui = tester();
    ui.set_reduced_motion(true);
    assert_eq!(visual(&ui).unwrap().0, 1.);
    assert!(!ui.frame_pending());
    ui.update(|view| view.open = false);
    assert!(visual(&ui).is_none());
    assert!(ui.find("Local 1").is_none());
    assert!(!ui.frame_pending());
}

#[test]
fn custom_tween_uses_the_same_deadline_for_paint_and_unmount() {
    let mut ui = TreeTester::render_with((600., 500.), true, |state: &mut bool, ui| {
        modal("Custom", *state)
            .tween(Duration::from_millis(220), Easing::Linear)
            .show(ui, |ui| {
                text("Body").color(Color::Literal(0xff0000)).show(ui);
            });
    });
    ui.advance(Duration::from_millis(110));
    assert!((visual(&ui).unwrap().0 - 0.5).abs() < 0.001);
    ui.advance(Duration::from_millis(110));
    assert_eq!(visual(&ui).unwrap().0, 1.);
    ui.set_model(false);
    ui.advance(Duration::from_millis(165));
    assert!((visual(&ui).unwrap().0 - 0.25).abs() < 0.001);
    ui.advance(Duration::from_millis(55));
    assert!(visual(&ui).is_none());
    assert!(!ui.frame_pending());
}
