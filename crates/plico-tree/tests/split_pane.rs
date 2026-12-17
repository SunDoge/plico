#[path = "../../../tests/support/semantic.rs"]
mod semantic;
use semantic::node;

use plico::Direction;
use plico_renderer::{
    FrameSource, Point, PointerButton, PointerEvent, PointerPhase, SemanticAction, SemanticNode,
    SemanticRole, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

struct Demo {
    value: f32,
    width: f32,
    vertical: bool,
    direction: Direction,
    percent: bool,
    moving: bool,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            value: 110.,
            width: 240.,
            vertical: false,
            direction: Direction::Ltr,
            percent: false,
            moving: false,
        }
    }
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(16.).align(Align::Start).show(ui, |ui| {
            let mut split = split_pane(&mut self.value)
                .moving(self.moving)
                .width(self.width)
                .height(180.)
                .direction(self.direction)
                .reset(if self.percent { 60. } else { 115. });
            if self.moving {
                split = split.gap(0.).limits(SplitLimits {
                    second_min: 120.,
                    ..Default::default()
                });
            }
            if self.percent {
                split = split.percent().second().gap(12.).limits(SplitLimits {
                    first_min: 70.,
                    second_max: 110.,
                    ..Default::default()
                });
            }
            if self.vertical {
                split = split.vertical();
            }
            // Fill both panes with interactive widgets so the overlap is exercised.
            split.show(
                ui,
                |ui| {
                    button("First").size_full().show(ui);
                },
                |ui| {
                    button("Second").size_full().show(ui);
                },
            );
        });
    }
}

fn divider(ui: &TreeTester<Demo>) -> SemanticNode {
    node(ui, SemanticRole::Separator, "Divider")
}

fn fixture(view: Demo) -> TreeTester<Demo> {
    TreeTester::with_viewport(view, Size::new(720., 400.))
}

fn point(handle: &SemanticNode) -> Point {
    let [left, top, right, bottom] = handle.bounds.map(f64::from);
    Point {
        x: (left + right) * 0.5,
        y: (top + bottom) * 0.5,
    }
}

fn pointer(ui: &mut TreeTester<Demo>, phase: PointerPhase, position: Point) {
    ui.source.dispatch(
        &mut ui.text,
        UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
            modifiers: Default::default(),
            properties: Default::default(),
        }),
    );
    ui.frame();
}

#[test]
fn grip_overlaps_both_panes_and_drag_preserves_overshoot() {
    let mut ui = fixture(Demo::default());
    let handle = divider(&ui);
    let start = Point {
        x: f64::from(handle.bounds[2]) - 0.5,
        ..point(&handle)
    };
    let at = |delta| Point {
        x: start.x + delta,
        y: start.y,
    };
    pointer(&mut ui, PointerPhase::Down, start);
    assert_eq!(ui.semantics().focus, Some(handle.id));
    pointer(&mut ui, PointerPhase::Move, at(200.));
    assert_eq!(ui.view().value, 199.);
    pointer(&mut ui, PointerPhase::Leave, at(200.));
    pointer(&mut ui, PointerPhase::Move, at(100.));
    assert_eq!(ui.view().value, 199.);
    pointer(&mut ui, PointerPhase::Move, at(75.));
    assert_eq!(ui.view().value, 185.);
    pointer(&mut ui, PointerPhase::Up, at(70.));
    assert_eq!(ui.view().value, 180.);
}

#[test]
fn divider_tab_order_keyboard_and_accessibility_follow_the_split_bounds() {
    let mut ui = fixture(Demo::default());
    let handle = divider(&ui);
    assert_eq!(handle.min_numeric_value, Some(40.));
    assert_eq!(handle.max_numeric_value, Some(199.));
    assert_eq!(handle.bounds[2] - handle.bounds[0], 6.);
    assert_eq!(point(&handle).x, 126.5);
    for id in [
        node(&ui, SemanticRole::Button, "First").id,
        handle.id,
        node(&ui, SemanticRole::Button, "Second").id,
    ] {
        ui.press_key("Tab");
        assert_eq!(ui.semantics().focus, Some(id));
    }
    ui.press_key("ArrowRight");
    assert_eq!(ui.view().value, 110.);
    ui.press_key("ArrowLeft");
    ui.press_key("Tab");
    ui.press_key("Tab");
    ui.press_key("ArrowRight");
    assert_eq!(ui.view().value, 120.);
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::SetNumericValue {
                target: handle.id,
                value: 182.5,
            })
    );
    ui.frame();
    assert_eq!(ui.view().value, 182.5);

    ui.source.update(|view| view.width = 180.);
    ui.frame();
    assert_eq!(divider(&ui).numeric_value, Some(139.));
    assert_eq!(ui.view().value, 182.5);
    ui.source.update(|view| view.width = 240.);
    ui.frame();
    assert_eq!(divider(&ui).numeric_value, Some(182.5));
}

#[test]
fn percentage_second_pane_supports_rtl_limits_and_double_click_reset() {
    let mut ui = fixture(Demo {
        value: 50.,
        percent: true,
        direction: Direction::Rtl,
        ..Default::default()
    });
    let handle = divider(&ui);
    assert_eq!(handle.numeric_value, Some(118.));
    assert_eq!(ui.view().value, 50.);
    ui.source
        .handle_semantic_action(SemanticAction::Focus { target: handle.id });
    ui.frame();
    ui.press_key("ArrowLeft");
    assert_eq!(divider(&ui).numeric_value, Some(128.));
    assert!((ui.view().value - 100. / 228. * 100.).abs() < 0.001);
    let center = point(&divider(&ui));
    for _ in 0..2 {
        pointer(&mut ui, PointerPhase::Down, center);
        pointer(&mut ui, PointerPhase::Up, center);
    }
    assert_eq!(ui.view().value, 60.);
    assert_eq!(divider(&ui).numeric_value, Some(118.));
}

#[test]
fn vertical_split_uses_down_and_exposes_the_standard_step() {
    let mut ui = fixture(Demo {
        vertical: true,
        value: 90.,
        ..Default::default()
    });
    let handle = divider(&ui);
    assert_eq!(handle.bounds[3] - handle.bounds[1], 6.);
    assert_eq!(handle.numeric_value_step, Some(10.));
    ui.source
        .handle_semantic_action(SemanticAction::Focus { target: handle.id });
    ui.frame();
    ui.press_key("ArrowDown");
    assert_eq!(ui.view().value, 100.);
}

#[test]
fn nested_split_clamps_to_its_parent_pane_and_recovers_the_saved_request() {
    struct Nested {
        outer: f32,
        inner: f32,
    }

    impl TreeView for Nested {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                split_pane(&mut self.outer)
                    .width(460.)
                    .height(130.)
                    .aria_label("Outer")
                    .show(
                        ui,
                        |_| {},
                        |ui| {
                            split_pane(&mut self.inner).fill().aria_label("Inner").show(
                                ui,
                                |_| {},
                                |_| {},
                            );
                        },
                    );
            });
        }
    }

    let mut ui = TreeTester::with_viewport(
        Nested {
            outer: 180.,
            inner: 90.,
        },
        Size::new(900., 320.),
    );
    let inner = |ui: &TreeTester<Nested>| {
        ui.semantics()
            .node_by_role(SemanticRole::Separator, "Inner", None)
            .unwrap()
            .clone()
    };
    let first = inner(&ui);
    assert_eq!(first.max_numeric_value, Some(238.));
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target: first.id })
    );
    ui.frame();
    ui.press_key("End");
    assert_eq!(ui.view().inner, 238.);
    assert_eq!(ui.view().outer, 180.);
    ui.source.update(|view| view.outer = 240.);
    ui.frame();
    assert_eq!(inner(&ui).numeric_value, Some(178.));
    assert_eq!(ui.view().inner, 238.);
    ui.source.update(|view| view.outer = 180.);
    ui.frame();
    let restored = inner(&ui);
    assert_eq!(restored.id, first.id);
    assert_eq!(restored.numeric_value, Some(238.));
}

#[test]
fn collapsing_split_respects_explicit_limits_but_can_pass_the_drag_minimum() {
    let mut ui = fixture(Demo {
        moving: true,
        ..Demo::default()
    });
    for width in [210., 30., 3.5, 0., 17.] {
        ui.source.update(|view| view.value = width);
        ui.frame();
        let pane = node(&ui, SemanticRole::Button, "Second");
        assert_eq!(pane.bounds[0], 16. + width.min(120.));
    }
}
