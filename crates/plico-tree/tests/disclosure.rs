use std::time::Duration;

use plico_renderer::{FrameSource, SemanticRole, UiEvent, WindowMetrics};
use plico_tree::{Size, TreeTester, prelude::*, widgets::DisclosurePose};

#[derive(Default)]
struct DisclosureDemo {
    open: bool,
}

impl TreeView for DisclosureDemo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).padding(12.).show(ui, |ui| {
            collapsible("Details", &mut self.open).show(ui, |ui| {
                button("Inside").height(80.).show(ui);
            });
            button("After").show(ui);
        });
    }
}

fn after_y(ui: &TreeTester<DisclosureDemo>) -> f32 {
    ui.semantics()
        .node_by_role(SemanticRole::Button, "After", None)
        .unwrap()
        .bounds[1]
}

#[test]
fn sampled_accordion_transfers_height_without_playback_history() {
    struct Demo(f32);
    impl TreeView for Demo {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                accordion().plain_rows(42.).show(ui, |ui| {
                    accordion_item("First", &mut false)
                        .at_pose(DisclosurePose {
                            extent: 1. - self.0,
                            opacity: 1. - self.0,
                        })
                        .show(ui, |ui| {
                            button("Closed content").height(80.).show(ui);
                        });
                    accordion_item("Second", &mut true)
                        .at_pose(DisclosurePose {
                            extent: self.0,
                            opacity: self.0,
                        })
                        .show(ui, |ui| {
                            button("Open content").height(80.).show(ui);
                        });
                });
                button("After").show(ui);
            });
        }
    }
    let mut test = TreeTester::new(Demo(0.5));
    let y = |test: &TreeTester<Demo>, label| {
        test.semantics()
            .node_by_role(SemanticRole::Button, label, None)
            .unwrap()
            .bounds[1]
    };
    let middle = y(&test, "Second");
    let after = y(&test, "After");
    assert!(
        test.semantics()
            .node_by_role(SemanticRole::Button, "Closed content", None)
            .is_none()
    );
    assert!(!test.frame_pending());
    test.source.update(|view| view.0 = 1.);
    test.frame();
    assert!(y(&test, "Second") < middle);
    assert_eq!(y(&test, "After"), after);
    test.source.update(|view| view.0 = 0.5);
    test.frame();
    assert_eq!(y(&test, "Second"), middle);
    assert!(!test.frame_pending());
}

#[test]
fn disclosure_reverses_from_the_current_height_and_reduced_motion_settles_immediately() {
    let mut ui = TreeTester::with_viewport(DisclosureDemo::default(), Size::new(400., 360.));
    let closed = after_y(&ui);
    ui.click("Details");
    assert_eq!(after_y(&ui), closed);
    assert!(ui.frame_pending());
    ui.advance(Duration::from_millis(80));
    let partial = after_y(&ui);
    assert!(partial > closed && partial < closed + 80.);
    ui.click("Details");
    assert_eq!(after_y(&ui), partial);
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Button, "Inside", None)
            .is_none()
    );
    ui.advance(Duration::from_millis(30));
    let reversing = after_y(&ui);
    assert!(reversing < partial && reversing > closed);
    ui.click("Details");
    assert_eq!(after_y(&ui), reversing);

    ui.source
        .handle_event(UiEvent::WindowMetrics(WindowMetrics {
            reduced_motion: true,
            ..Default::default()
        }));
    ui.frame();
    assert!(!ui.frame_pending());
    assert_eq!(after_y(&ui), closed + 80.);
    ui.click("Details");
    assert_eq!(after_y(&ui), closed);
    assert!(!ui.frame_pending());
}

#[test]
fn accordion_arrows_skip_disabled_headers_and_leave_panel_tab_order_intact() {
    #[derive(Default)]
    struct Demo(bool);
    impl TreeView for Demo {
        fn show(&mut self, ui: &mut Ui<'_>) {
            accordion().show(ui, |ui| {
                accordion_item("First", &mut true).show(ui, |ui| {
                    button("Inside first").show(ui);
                });
                accordion_item("Disabled", &mut true)
                    .disabled(true)
                    .show(ui, |ui| {
                        button("Inside disabled").show(ui);
                    });
                accordion_item("Last", &mut self.0).show(ui, |ui| {
                    button("Inside last").show(ui);
                });
            });
        }
    }
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(400., 360.));
    let focused = |ui: &TreeTester<Demo>, name| {
        let semantics = ui.semantics();
        let node = semantics
            .node_by_role(SemanticRole::Button, name, None)
            .unwrap();
        assert_eq!(semantics.focus, Some(node.id), "expected focus on {name}");
    };
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Button, "Inside disabled", None)
            .is_none()
    );
    ui.press_key("Tab");
    focused(&ui, "First");
    ui.press_key("ArrowUp");
    focused(&ui, "First");
    ui.press_key("ArrowDown");
    focused(&ui, "Last");
    ui.press_key("ArrowDown");
    focused(&ui, "Last");
    ui.press_key("Home");
    focused(&ui, "First");
    ui.press_key("End");
    focused(&ui, "Last");
    ui.press_key("Home");
    focused(&ui, "First");
    ui.press_key("Tab");
    focused(&ui, "Inside first");
    ui.press_key("Tab");
    focused(&ui, "Last");
    ui.press_key("Space");
    ui.advance(Duration::from_millis(200));
    ui.press_key("Tab");
    focused(&ui, "Inside last");

    ui.source.update(|demo| demo.0 = false);
    ui.frame();
    focused(&ui, "Last");
}
