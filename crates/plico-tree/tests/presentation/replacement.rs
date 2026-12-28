use plico_tree::{
    TreeTester,
    prelude::*,
    testing::{MotionBudget, TestState},
    widgets::ButtonWidget,
};

const HALF: Duration = Duration::from_millis(100);
const LINEAR: Animation = Animation::tween(Duration::from_millis(200), Easing::Linear);

#[component]
#[rustfmt::skip]
fn show_screen(details: &mut bool, ui: &mut Ui<'_>) {
    column().size_full().show(ui, |ui| {
        if *details {
            column().absolute(200., 100.).size(180., 120.).clip(true).show(ui, |ui| {
                column().size(160., 100.).background(Color::Accent).track_hover().group("Hero").matched_geometry(7)
                    .animate_layout(LINEAR).show_empty(ui);
            });
        } else {
            row().absolute(20., 20.).square(100.).show(ui, |ui| {
                column().size(80., 60.).background(Color::Accent).track_hover().group("Hero").matched_geometry(7)
                    .animate_layout(LINEAR).show_empty(ui);
            });
        }
    });
}

#[test]
fn matches_across_pages_and_reverses_from_displayed_geometry() {
    let mut ui = TreeTester::new(TestState::new(false, show_screen));
    let rect = |ui: &TreeTester<TestState<bool>>| ui.expect("Hero").bounds;
    let first = rect(&ui);
    ui.set_model(true);
    assert_eq!(rect(&ui), first);
    ui.advance(HALF);
    let middle = rect(&ui);
    assert_eq!(middle, [110., 60., 230., 140.]);
    // Outside the destination parent's clip, still in the lifted element.
    assert_eq!(
        ui.source
            .hit_test(plico_renderer::Point { x: 120., y: 70. })
            .unwrap()
            .raw(),
        ui.expect("Hero").id
    );
    ui.set_model(false);
    assert_eq!(rect(&ui), middle);
    let frames = ui.assert_motion(
        MotionBudget {
            interval: Duration::from_millis(20),
            frames: 11,
            step: 14.,
            ..Default::default()
        },
        |ui| rect(ui).map(f64::from),
    );
    assert!(frames.len() >= 10);
    assert_eq!(rect(&ui), first);
}

#[component]
#[rustfmt::skip]
fn show_panel(open: &mut bool, ui: &mut Ui<'_>) {
    column().show(ui, |ui| {
        presence(*open).slide(0., 40.).animation(LINEAR).child(button("Close")).show(ui);
        animated_content(*open).animation(LINEAR).show(ui, |ui, page| {
            button(if page { "A" } else { "B" }).show(ui);
        });
    });
}

#[test]
fn exiting_children_are_retained_inert_and_reversible() {
    let mut ui = TreeTester::new(TestState::new(true, show_panel));
    let button_id = |ui: &TreeTester<TestState<bool>>, label: &str| {
        ui.source
            .tree
            .find_widget::<ButtonWidget>(|b| b.label == label)
    };
    let id = button_id(&ui, "Close").unwrap();
    let a = button_id(&ui, "A");
    ui.set_model(false);
    ui.advance(HALF);
    assert_eq!(button_id(&ui, "A"), a);
    assert!(ui.find("A").is_none() && ui.find("Close").is_none());
    assert!(ui.find("B").is_some());
    let halfway = ui.source.tree.rect_of(id).unwrap();
    ui.set_model(true);
    assert_eq!(button_id(&ui, "Close"), Some(id));
    assert_eq!(ui.source.tree.rect_of(id), Some(halfway));
    assert!(ui.settle_for(20, HALF));
    ui.set_model(false);
    assert!(ui.settle_for(20, HALF));
    assert!(button_id(&ui, "Close").is_none() && button_id(&ui, "A").is_none());
}

#[test]
fn number_semantics_only_expose_the_target_even_during_interruption() {
    let mut ui = TreeTester::new(TestState::new(-1234.56, |state: &mut f64, ui| {
        animated_number(*state)
            .precision(2)
            .grouping(true)
            .animation(LINEAR)
            .show(ui);
    }));
    assert!(ui.find("-1,234.56").is_some());
    for (value, label) in [(23.25, "23.25"), (-9.99, "-9.99"), (0., "0.00")] {
        ui.set_model(value);
        ui.advance(HALF);
        assert!(ui.find(label).is_some());
        assert!(ui.find("0").is_none());
    }
    assert!(ui.settle_for(10, HALF));
    ui.set_model(f64::NAN);
    assert!(ui.find("—").is_some());
}

#[test]
fn reduced_motion_immediately_removes_outgoing_layers() {
    let mut ui = TreeTester::new(TestState::new(true, show_panel));
    ui.source
        .tree
        .set_display_preferences(plico::DisplayPreferences::REDUCED_MOTION);
    ui.set_model(false);
    assert!(
        ui.source
            .tree
            .find_widget::<ButtonWidget>(|b| b.label == "Close" || b.label == "A")
            .is_none()
    );
    assert!(!ui.frame_pending());
}

#[test]
#[should_panic(expected = "exceeded budget")]
fn detects_a_discontinuous_sample() {
    let mut ui = TreeTester::new(TestState::new(false, show_screen));
    ui.set_model(true);
    ui.assert_motion(
        MotionBudget {
            step: 1.,
            ..Default::default()
        },
        |ui| ui.expect("Hero").bounds.map(f64::from),
    );
}

#[test]
fn matched_glass_uses_displayed_radius_and_frost_even_without_movement() {
    #[rustfmt::skip]
    fn show(changed: &mut bool, ui: &mut Ui<'_>) {
        let (radius, frost) = if *changed { (24., 0.8) } else { (4., 0.2) };
        row().key(*changed).size_full().show(ui, |ui| {
            column().size(160., 80.).radius(radius).material(LiquidGlass {
                frost,
                ..Default::default()
            }).matched_geometry("preview").animate_layout(LINEAR).show_empty(ui);
        });
    }
    let mut ui = TreeTester::new(TestState::new(false, show));
    let sample = |ui: &TreeTester<TestState<bool>>| {
        ui.scene
            .find_command_map(|command| {
                if let plico_renderer::PaintCommand::Shader { effect, .. } = command {
                    Some([effect.values()[0], effect.values()[1]])
                } else {
                    None
                }
            })
            .unwrap()
    };
    assert_eq!(sample(&ui), [4., 0.2]);
    ui.set_model(true);
    assert_eq!(sample(&ui), [4., 0.2]);
    assert!(ui.frame_pending());
    ui.advance(HALF);
    assert_eq!(sample(&ui), [14., 0.5]);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.set_model(false);
    assert_eq!(sample(&ui), [14., 0.5]);
    assert!(ui.settle_for(4, HALF));
    assert_eq!(sample(&ui), [4., 0.2]);
}

#[test]
fn matched_glass_survives_unmount_and_reversal_into_an_opaque_surface() {
    #[rustfmt::skip]
    fn show(selected: &mut bool, ui: &mut Ui<'_>) {
        row().key(*selected).size_full().show(ui, |ui| {
            let face = column().size(160., 80.).radius(12.);
            let face = if *selected { face.material(LiquidGlass::regular()) } else { face.background(Color::Panel) };
            face.matched_geometry("card").animate_layout(LINEAR).show(ui, |_| {});
        });
    }

    let mut ui = TreeTester::new(TestState::new(true, show));
    let has_glass = |ui: &TreeTester<TestState<bool>>| {
        ui.scene.any_command(|command| {
            matches!(command, plico_renderer::PaintCommand::Shader { effect, .. } if effect.reads_backdrop())
        })
    };
    assert!(has_glass(&ui));
    ui.set_model(false);
    ui.advance(HALF);
    assert!(has_glass(&ui));
    ui.set_model(true);
    assert!(has_glass(&ui));
    assert!(ui.settle_for(4, HALF));
    assert!(has_glass(&ui));
    ui.set_model(false);
    assert!(ui.settle_for(4, HALF));
    assert!(!has_glass(&ui));
}
