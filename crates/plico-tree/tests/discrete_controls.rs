use std::time::Duration;

use plico::Direction;
use plico_renderer::{
    FrameSource, Modifiers, Point, PointerButton, PointerEvent, PointerPhase, PointerProperties,
    SemanticAction, SemanticNode, SemanticRole, UiEvent,
};
use plico_tree::{TreeTester, prelude::*};

struct Controls {
    rating: usize,
    quantity: f64,
    direction: Direction,
}

impl TreeView for Controls {
    fn show(&mut self, ui: &mut Ui<'_>) {
        ui.provide(self.direction, |ui| {
            column().padding(20.).gap(8.).show(ui, |ui| {
                rating(ui, "Rating", &mut self.rating, 5);
                stepper(ui, "Quantity", &mut self.quantity, 0. ..=5., 0.5);
                button("After").show(ui);
            });
        });
    }
}

fn node(tester: &TreeTester<Controls>, role: SemanticRole, label: &str) -> SemanticNode {
    tester
        .semantics()
        .node_by_role(role, label, None)
        .unwrap()
        .clone()
}

#[test]
fn rating_is_one_named_slider_with_pointer_toggle_and_rtl_keyboard_steps() {
    let mut tester = TreeTester::new(Controls {
        rating: 3,
        quantity: 2.,
        direction: Direction::Rtl,
    });
    let rating = node(&tester, SemanticRole::Slider, "Rating");
    assert_eq!(rating.numeric_value_step, Some(1.));
    assert_eq!(rating.min_numeric_value, Some(0.));
    assert_eq!(rating.max_numeric_value, Some(5.));
    let [left, top, _, bottom] = rating.bounds;
    tester.click_point(left + 5., (top + bottom) * 0.5);
    assert_eq!(tester.view().rating, 5);
    tester.click_point(left + 5., (top + bottom) * 0.5);
    assert_eq!(tester.view().rating, 0);
    tester.press_key("ArrowLeft");
    assert_eq!(tester.view().rating, 1);
    tester.press_key("ArrowRight");
    assert_eq!(tester.view().rating, 0);
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::SetNumericValue {
                target: rating.id,
                value: 4.,
            })
    );
    tester.frame();
    assert_eq!(tester.view().rating, 4);
}

#[test]
fn stepper_repeats_on_the_frame_clock_and_stops_on_leave_and_at_the_limit() {
    let mut tester = TreeTester::new(Controls {
        rating: 3,
        quantity: 2.,
        direction: Direction::Ltr,
    });
    let stepper = node(&tester, SemanticRole::SpinButton, "Quantity");
    let [left, top, right, bottom] = stepper.bounds;
    let pointer = |phase, position| {
        let down = phase == PointerPhase::Down;
        UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button: down.then_some(PointerButton::Primary),
            buttons: u32::from(down),
            modifiers: Modifiers::empty(),
            properties: PointerProperties::default(),
        })
    };
    let arrow = Point {
        x: f64::from((left + right) * 0.5),
        y: f64::from(top + (bottom - top) * 0.25),
    };
    tester
        .source
        .handle_event(pointer(PointerPhase::Down, arrow));
    tester.frame();
    assert_eq!(tester.view().quantity, 2.5);

    tester.advance(Duration::from_millis(399));
    assert_eq!(tester.view().quantity, 2.5);
    tester.advance(Duration::from_millis(1));
    assert_eq!(tester.view().quantity, 3.);
    tester.advance(Duration::from_millis(160));
    assert_eq!(tester.view().quantity, 4.);

    tester
        .source
        .handle_event(pointer(PointerPhase::Leave, arrow));
    tester.frame();
    assert!(tester.source.animation_deadline().is_none());
    tester.advance(Duration::from_millis(500));
    assert_eq!(tester.view().quantity, 4.);
    tester.press_key("End");
    assert_eq!(tester.view().quantity, 5.);
    tester
        .source
        .handle_event(pointer(PointerPhase::Down, arrow));
    tester.frame();
    assert!(tester.source.animation_deadline().is_none());
    assert_eq!(tester.view().quantity, 5.);
}

#[test]
fn rating_and_stepper_each_have_one_tab_stop_with_range_keys() {
    let mut tester = TreeTester::new(Controls {
        rating: 0,
        quantity: 2.,
        direction: Direction::Ltr,
    });
    let rating = node(&tester, SemanticRole::Slider, "Rating");
    let stepper = node(&tester, SemanticRole::SpinButton, "Quantity");
    let after = node(&tester, SemanticRole::Button, "After");
    let snapshot = tester.semantics();
    assert_eq!(
        snapshot
            .nodes
            .iter()
            .filter(|node| node.role == SemanticRole::Button)
            .count(),
        1
    );
    assert_eq!(
        snapshot
            .nodes
            .iter()
            .filter(|node| node.role == SemanticRole::SpinButton)
            .count(),
        1
    );

    tester.press_key("Tab");
    assert_eq!(tester.semantics().focus, Some(rating.id));
    for (key, expected) in [("ArrowRight", 1), ("ArrowUp", 2), ("End", 5), ("Home", 0)] {
        tester.press_key(key);
        assert_eq!(tester.view().rating, expected);
    }

    tester.press_key("Tab");
    assert_eq!(tester.semantics().focus, Some(stepper.id));
    for (key, expected) in [
        ("ArrowUp", 2.5),
        ("ArrowLeft", 2.),
        ("End", 5.),
        ("Home", 0.),
    ] {
        tester.press_key(key);
        assert_eq!(tester.view().quantity, expected);
    }

    tester.press_key("Tab");
    assert_eq!(tester.semantics().focus, Some(after.id));
}
