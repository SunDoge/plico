use std::time::Duration;

use plico::{AttachmentPoint, Motion};
use plico_renderer::{FrameSource, PaintCommand, SemanticAction, SemanticNode, SemanticRole};
use plico_tree::{Size, TreeTester, prelude::*};

struct Demo {
    open: bool,
    disabled: bool,
    focus_on_open: bool,
    clicks: usize,
    shows: usize,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            open: false,
            disabled: false,
            focus_on_open: true,
            clicks: 0,
            shows: 0,
        }
    }
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        column()
            .size_full()
            .padding(12.)
            .justify(Justify::End)
            .align(Align::End)
            .show(ui, |ui| {
                button("Before").show(ui);
                let clicked = anchored_popover("Options", &mut self.open)
                    .disabled(self.disabled)
                    .focus_on_open(self.focus_on_open)
                    .dismiss_on_tab(true)
                    .width(240.)
                    .edge_margin(8.)
                    .gap(6.)
                    .attachment(AttachmentPoint::BottomStart, AttachmentPoint::TopStart)
                    .show(ui, |ui| {
                        text("Project options").show(ui);
                        button("Unavailable").disabled(true).show(ui);
                        button("Apply").show(ui).clicked()
                    });
                if clicked == Some(true) {
                    self.open = false;
                    self.clicks += 1;
                    ui.request_rebuild();
                }
                button("After").show(ui);
            });
    }
}

fn panel<V: TreeView>(ui: &TreeTester<V>, label: &str) -> SemanticNode {
    ui.semantics()
        .node_by_role(SemanticRole::Dialog, label, None)
        .unwrap()
        .clone()
}

fn pointer_click<V: TreeView>(ui: &mut TreeTester<V>, label: &str) {
    let [left, top, right, bottom] = ui.find(label).unwrap().bounds;
    ui.click_point((left + right) / 2., (top + bottom) / 2.);
}

fn focus<V: TreeView>(ui: &mut TreeTester<V>, target: u64) {
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target })
    );
    ui.frame();
}

#[test]
fn panel_flips_and_reanchors_on_resize_without_remounting_controls() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(600., 400.));
    pointer_click(&mut ui, "Options");
    let original = panel(&ui, "Options").id;
    let apply = ui.find("Apply").unwrap().id;
    assert_eq!(ui.semantics().focus, Some(apply));
    ui.resize(260, 220);
    let trigger = ui.find("Options").unwrap();
    let panel = panel(&ui, "Options");
    assert_eq!(panel.id, original);
    assert_eq!(ui.find("Apply").unwrap().id, apply);
    assert_eq!(panel.states.modal, Some(false));
    assert_eq!(ui.semantics().modal_root, None);
    assert!(panel.bounds[3] <= trigger.bounds[1] - 5.);
    assert!(panel.bounds[0] >= 8. && panel.bounds[2] <= 252.);
    pointer_click(&mut ui, "Apply");
    assert_eq!(ui.view().clicks, 1);
    assert!(!ui.view().open);
    assert_eq!(ui.semantics().focus, Some(trigger.id));
}

#[test]
fn tab_leaves_at_the_trigger_and_exit_does_not_steal_focus() {
    for (backwards, next) in [(false, "After"), (true, "Before")] {
        let mut ui = TreeTester::new(Demo::default());
        pointer_click(&mut ui, "Options");
        let modifiers = if backwards {
            plico::Modifiers::SHIFT
        } else {
            plico::Modifiers::empty()
        };
        ui.source.dispatch(
            &mut ui.text,
            plico_renderer::UiEvent::Key(plico_renderer::KeyEvent::logical(
                plico_renderer::KeyPhase::Down,
                "Tab",
                modifiers,
            )),
        );
        ui.frame();
        assert!(!ui.view().open);
        let id = ui.find(next).unwrap().id;
        assert_eq!(ui.semantics().focus, Some(id));
        ui.advance(Duration::from_secs(1));
        assert_eq!(ui.semantics().focus, Some(id));
    }
}

#[test]
fn disabled_button_refuses_programmatic_opens_and_pointer_activation() {
    let mut ui = TreeTester::new(Demo {
        open: true,
        disabled: true,
        ..Default::default()
    });
    assert!(ui.find("Options").unwrap().disabled);
    assert!(!ui.view().open);
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Dialog, "Options", None)
            .is_none()
    );
    pointer_click(&mut ui, "Options");
    assert!(!ui.view().open);
}

#[test]
fn programmatic_open_can_retire_without_moving_unrelated_focus() {
    let mut ui = TreeTester::new(Demo {
        focus_on_open: false,
        ..Default::default()
    });
    let after = ui.find("After").unwrap().id;
    focus(&mut ui, after);
    ui.source.update(|view| view.open = true);
    ui.frame();
    assert_eq!(ui.semantics().focus, Some(after));
    ui.source.update(|view| view.open = false);
    ui.frame();
    ui.advance(Duration::from_secs(1));
    assert_eq!(ui.semantics().focus, Some(after));
}

fn has_focus_ring(ui: &TreeTester<Demo>) -> bool {
    use kurbo::Shape;
    let item = ui.find("Apply").unwrap().bounds;
    ui.scene.flattened().commands.iter().any(|command| {
        let PaintCommand::Stroke {
            shape, transform, ..
        } = command
        else {
            return false;
        };
        let stroke = transform.transform_rect_bbox(shape.bounding_box());
        (stroke.y0 - f64::from(item[1])).abs() < 8.
            && (stroke.width() - f64::from(item[2] - item[0])).abs() < 12.
    })
}

#[test]
fn automatic_focus_preserves_pointer_and_keyboard_modality() {
    let mut ui = TreeTester::new(Demo::default());
    pointer_click(&mut ui, "Options");
    ui.advance(Duration::from_millis(150));
    assert_eq!(ui.semantics().focus, Some(ui.find("Apply").unwrap().id));
    assert!(!has_focus_ring(&ui));
    pointer_click(&mut ui, "Apply");
    let trigger = ui.find("Options").unwrap().id;
    assert_eq!(ui.semantics().focus, Some(trigger));
    focus(&mut ui, trigger);
    ui.press_key("Enter");
    ui.advance(Duration::from_millis(200));
    assert!(has_focus_ring(&ui));
}

#[test]
fn animation_frames_keep_declaration_and_layout_idle() {
    let mut ui = TreeTester::new(Demo {
        focus_on_open: false,
        ..Default::default()
    });
    ui.source.update(|view| view.open = true);
    ui.frame();
    ui.advance(Duration::from_millis(10));
    let before = ui.view().shows;
    ui.advance(Duration::from_millis(60));
    assert_eq!(ui.view().shows, before);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_paint_runs(), 1);
}

#[test]
fn popup_in_modal_is_non_modal_and_cannot_activate_hidden_background() {
    struct Nested {
        open: bool,
        parent: bool,
        outside: usize,
    }
    impl TreeView for Nested {
        fn show(&mut self, ui: &mut Ui<'_>) {
            if button("Outside").show(ui).clicked() {
                self.outside += 1;
            }
            if modal("Parent", self.parent)
                .motion(Motion::None)
                .show(ui, |ui| {
                    anchored_popover("Child popup", &mut self.open)
                        .motion(Motion::None)
                        .show(ui, |ui| {
                            button("Child action").show(ui);
                        });
                    button("Parent action").show(ui);
                })
                .dismissed()
            {
                self.parent = false;
            }
        }
    }
    let mut ui = TreeTester::new(Nested {
        open: false,
        parent: false,
        outside: 0,
    });
    let outside = ui.find("Outside").unwrap().id;
    ui.source.update(|view| view.parent = true);
    ui.frame();
    pointer_click(&mut ui, "Child popup");
    assert!(ui.find("Child action").is_some());
    let trigger = ui.find("Child popup").unwrap();
    assert_eq!(trigger.controls, vec![panel(&ui, "Child popup").id]);
    assert_eq!(ui.semantics().modal_root, Some(panel(&ui, "Parent").id));
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Click { target: outside })
    );
    ui.press_key("Escape");
    assert!(ui.view().parent && !ui.view().open);
    assert_eq!(ui.semantics().focus, Some(trigger.id));
    assert_eq!(ui.view().outside, 0);
}
