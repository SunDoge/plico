use plico_tree::{TreeTester, prelude::*, testing::MotionBudget, widgets::ButtonWidget};
use std::time::Duration;
const HALF: Duration = Duration::from_millis(100);
const LINEAR: Animation = Animation::tween(Duration::from_millis(200), Easing::Linear);

struct Screen(bool);
impl TreeView for Screen {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().show(ui, |ui| {
            if self.0 {
                column()
                    .absolute(200., 100.)
                    .size(180., 120.)
                    .clip(true)
                    .show(ui, |ui| {
                        column()
                            .size(160., 100.)
                            .background(Color::Accent)
                            .track_hover()
                            .group("Hero")
                            .matched_geometry(7)
                            .animate_layout(LINEAR)
                            .show(ui, |_| {});
                    });
            } else {
                row().absolute(20., 20.).size(100., 100.).show(ui, |ui| {
                    column()
                        .size(80., 60.)
                        .background(Color::Accent)
                        .track_hover()
                        .group("Hero")
                        .matched_geometry(7)
                        .animate_layout(LINEAR)
                        .show(ui, |_| {});
                });
            }
        });
    }
}

#[test]
fn matches_across_pages_and_reverses_from_displayed_geometry() {
    let mut ui = TreeTester::new(Screen(false));
    let rect = |ui: &TreeTester<Screen>| ui.find("Hero").unwrap().bounds;
    let first = rect(&ui);
    ui.source.update(|v| v.0 = true);
    ui.frame();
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
        ui.find("Hero").unwrap().id
    );
    ui.source.update(|v| v.0 = false);
    ui.frame();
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

struct Panel(bool);
impl TreeView for Panel {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            presence(self.0)
                .slide(0., 40.)
                .animation(LINEAR)
                .show(ui, |ui| {
                    button("Close").show(ui);
                });
            animated_content(self.0)
                .animation(LINEAR)
                .show(ui, |ui, page| {
                    button(if page { "A" } else { "B" }).show(ui);
                });
        });
    }
}

#[test]
fn exiting_children_are_retained_inert_and_reversible() {
    let mut ui = TreeTester::new(Panel(true));
    let button_id = |ui: &TreeTester<Panel>, label: &str| {
        ui.source
            .tree
            .find_widget::<ButtonWidget>(|b| b.label == label)
    };
    let id = button_id(&ui, "Close").unwrap();
    let a = button_id(&ui, "A");
    ui.source.update(|v| v.0 = false);
    ui.frame();
    ui.advance(HALF);
    assert_eq!(button_id(&ui, "A"), a);
    assert!(ui.find("A").is_none() && ui.find("Close").is_none());
    assert!(ui.find("B").is_some());
    let halfway = ui.source.tree.rect_of(id).unwrap();
    ui.source.update(|v| v.0 = true);
    ui.frame();
    assert_eq!(button_id(&ui, "Close"), Some(id));
    assert_eq!(ui.source.tree.rect_of(id), Some(halfway));
    assert!(ui.settle_for(20, HALF));
    ui.source.update(|v| v.0 = false);
    ui.frame();
    assert!(ui.settle_for(20, HALF));
    assert!(button_id(&ui, "Close").is_none() && button_id(&ui, "A").is_none());
}

#[test]
fn number_semantics_only_expose_the_target_even_during_interruption() {
    struct Number(f64);
    impl TreeView for Number {
        fn show(&mut self, ui: &mut Ui<'_>) {
            animated_number(self.0)
                .precision(2)
                .grouping(true)
                .animation(LINEAR)
                .show(ui);
        }
    }
    let mut ui = TreeTester::new(Number(-1234.56));
    assert!(ui.find("-1,234.56").is_some());
    for (value, label) in [(23.25, "23.25"), (-9.99, "-9.99"), (0., "0.00")] {
        ui.source.update(|v| v.0 = value);
        ui.frame();
        ui.advance(HALF);
        assert!(ui.find(label).is_some());
        assert!(ui.find("0").is_none());
    }
    assert!(ui.settle_for(10, HALF));
    ui.source.update(|v| v.0 = f64::NAN);
    ui.frame();
    assert!(ui.find("—").is_some());
}

#[test]
fn reduced_motion_immediately_removes_outgoing_layers() {
    let mut ui = TreeTester::new(Panel(true));
    ui.source
        .tree
        .set_display_preferences(plico::DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
    ui.source.update(|v| v.0 = false);
    ui.frame();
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
    let mut ui = TreeTester::new(Screen(false));
    ui.source.update(|v| v.0 = true);
    ui.frame();
    ui.assert_motion(
        MotionBudget {
            step: 1.,
            ..Default::default()
        },
        |ui| ui.find("Hero").unwrap().bounds.map(f64::from),
    );
}

#[test]
fn matched_glass_uses_displayed_radius_and_frost_even_without_movement() {
    struct Glass(bool);
    impl TreeView for Glass {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let (radius, frost) = if self.0 { (24., 0.8) } else { (4., 0.2) };
            row().key(self.0).size_full().show(ui, |ui| {
                column()
                    .size(160., 80.)
                    .radius(radius)
                    .material(LiquidGlass {
                        frost,
                        ..Default::default()
                    })
                    .matched_geometry("preview")
                    .animate_layout(LINEAR)
                    .show(ui, |_| {});
            });
        }
    }
    let mut ui = TreeTester::new(Glass(false));
    let sample = |ui: &TreeTester<Glass>| {
        ui.scene
            .flattened()
            .commands
            .iter()
            .find_map(|command| {
                if let plico_renderer::PaintCommand::Shader { effect, .. } = command {
                    Some([effect.values()[0], effect.values()[1]])
                } else {
                    None
                }
            })
            .unwrap()
    };
    assert_eq!(sample(&ui), [4., 0.2]);
    ui.source.update(|v| v.0 = true);
    ui.frame();
    assert_eq!(sample(&ui), [4., 0.2]);
    assert!(ui.frame_pending());
    ui.advance(HALF);
    assert_eq!(sample(&ui), [14., 0.5]);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.source.update(|v| v.0 = false);
    ui.frame();
    assert_eq!(sample(&ui), [14., 0.5]);
    assert!(ui.settle_for(4, HALF));
    assert_eq!(sample(&ui), [4., 0.2]);
}

#[test]
fn matched_glass_survives_unmount_and_reversal_into_an_opaque_surface() {
    struct Card(bool);

    impl TreeView for Card {
        fn show(&mut self, ui: &mut Ui<'_>) {
            row().key(self.0).size_full().show(ui, |ui| {
                let face = column().size(160., 80.).radius(12.);
                let face = if self.0 {
                    face.material(LiquidGlass::regular())
                } else {
                    face.background(Color::Panel)
                };
                face.matched_geometry("card")
                    .animate_layout(LINEAR)
                    .show(ui, |_| {});
            });
        }
    }

    let mut ui = TreeTester::new(Card(true));
    let has_glass = |ui: &TreeTester<Card>| {
        ui.scene.flattened().commands.iter().any(|command| {
            matches!(command, plico_renderer::PaintCommand::Shader { effect, .. } if effect.reads_backdrop())
        })
    };
    assert!(has_glass(&ui));
    ui.source.update(|v| v.0 = false);
    ui.frame();
    ui.advance(HALF);
    assert!(has_glass(&ui));
    ui.source.update(|v| v.0 = true);
    ui.frame();
    assert!(has_glass(&ui));
    assert!(ui.settle_for(4, HALF));
    assert!(has_glass(&ui));
    ui.source.update(|v| v.0 = false);
    ui.frame();
    assert!(ui.settle_for(4, HALF));
    assert!(!has_glass(&ui));
}
