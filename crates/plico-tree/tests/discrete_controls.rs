use plico_tree::testing::prelude::*;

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

#[test]
fn rating_is_one_named_slider_with_pointer_toggle_and_rtl_keyboard_steps() {
    let mut tester = TreeTester::new(Controls {
        rating: 3,
        quantity: 2.,
        direction: Direction::Rtl,
    });
    let rating = tester.node(SemanticRole::Slider, "Rating");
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
    tester.perform_action(SemanticAction::SetNumericValue {
        target: rating.id,
        value: 4.,
    });
    assert_eq!(tester.view().rating, 4);
}

#[test]
fn stepper_repeats_on_the_frame_clock_and_stops_on_leave_and_at_the_limit() {
    let mut tester = TreeTester::new(Controls {
        rating: 3,
        quantity: 2.,
        direction: Direction::Ltr,
    });
    let stepper = tester.node(SemanticRole::SpinButton, "Quantity");
    let [left, top, right, bottom] = stepper.bounds;
    let pointer = |phase, position| UiEvent::mouse_drag(phase, position, Modifiers::empty());
    let arrow = Point::new(
        f64::from((left + right) * 0.5),
        f64::from(top + (bottom - top) * 0.25),
    );
    tester.send_event(pointer(PointerPhase::Down, arrow));
    assert_eq!(tester.view().quantity, 2.5);

    tester.advance(Duration::from_millis(399));
    assert_eq!(tester.view().quantity, 2.5);
    tester.advance(Duration::from_millis(1));
    assert_eq!(tester.view().quantity, 3.);
    tester.advance(Duration::from_millis(160));
    assert_eq!(tester.view().quantity, 4.);

    tester.send_event(pointer(PointerPhase::Leave, arrow));
    assert!(tester.source.animation_deadline().is_none());
    tester.advance(Duration::from_millis(500));
    assert_eq!(tester.view().quantity, 4.);
    tester.press_key("End");
    assert_eq!(tester.view().quantity, 5.);
    tester.send_event(pointer(PointerPhase::Down, arrow));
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
    let rating = tester.node(SemanticRole::Slider, "Rating");
    let stepper = tester.node(SemanticRole::SpinButton, "Quantity");
    let after = tester.node(SemanticRole::Button, "After");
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
    tester.assert_focused(rating.id);
    for (key, expected) in [("ArrowRight", 1), ("ArrowUp", 2), ("End", 5), ("Home", 0)] {
        tester.press_key(key);
        assert_eq!(tester.view().rating, expected);
    }

    tester.press_key("Tab");
    tester.assert_focused(stepper.id);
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
    tester.assert_focused(after.id);
}

#[test]
fn descending_bounds_preserve_slider_endpoints_but_stepper_uses_the_grid() {
    let bounds = [1., 0.];
    let range = plico::NumericRange::new(0., bounds[0]..=bounds[1], 0.3);
    assert_eq!(range.snap_to_grid(1.), 0.9);
    let mut tester = TreeTester::new(TestState::new(0., |value, ui| {
        let [a, b] = [1., 0.];
        slider("Progress", value, a..=b).step(0.3).show(ui);
    }));
    tester.set_slider_value("Progress", 0.61);
    assert_eq!(tester.view().model, 0.6);
    tester.set_slider_value("Progress", 1.);
    assert_eq!(tester.view().model, 1.);
}

#[test]
fn date_and_time_wheels_commit_valid_dates_and_handle_noon() {
    use plico::{CalendarDate, TimeOfDay};
    use plico_tree::widgets::mobile::{Look, wheel_date_picker, wheel_time_picker};
    let date = CalendarDate::new(2024, 1, 31).unwrap();
    let mut ui = TreeTester::new(TestState::new(
        (date, TimeOfDay::MIDNIGHT),
        |(day, time), ui| {
            column().show(ui, |ui| {
                wheel_date_picker(ui, day, Look::Cupertino);
                wheel_time_picker(ui, time, true);
            });
        },
    ));
    ui.frame();
    assert!(ui.has_text("January"));
    assert!(!ui.has_text("1924"));
    ui.set_slider_value("Month", 1.);
    assert_eq!(ui.view().model.0, CalendarDate::new(2024, 2, 29).unwrap());
    ui.set_slider_value("Year", 101.);
    assert_eq!(ui.view().model.0, CalendarDate::new(2025, 2, 28).unwrap());
    ui.set_slider_value("Day period", 1.);
    assert_eq!(ui.view().model.1, TimeOfDay::new(12, 0).unwrap());
    ui.set_slider_value("Minute", 59.);
    assert_eq!(ui.view().model.1, TimeOfDay::new(12, 59).unwrap());
}

#[test]
fn slider_faces_animate_their_thumbs_without_redeclaring() {
    for label in ["Single", "Span minimum", "Span maximum", "Hue", "Opacity"] {
        let mut t = TreeTester::render_with(
            (260., 520.),
            (0, Color::rgba(255, 0, 0, 255)),
            |(builds, color), ui| {
                *builds += 1;
                column().width(200.).gap(8.).show(ui, |ui| {
                    slider("Single", &mut 0.5, 0. ..=1.).show(ui);
                    range_slider("Span", &mut 0.25, &mut 0.75, 0. ..=1.).show(ui);
                    color_picker(color).show(ui);
                });
            },
        );
        let point = Point::center_of(t.node_bounds(SemanticRole::Slider, label));
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            t.send_event(UiEvent::mouse_drag(phase, point, Modifiers::empty()));
            let start = t.view().model;
            t.advance(Duration::from_millis(75));
            assert!(t.frame_pending(), "{label} {phase:?}");
            t.advance(Duration::from_millis(75));
            assert!(!t.frame_pending(), "{label} {phase:?}");
            assert_eq!(t.view().model, start);
        }
    }
}

#[test]
fn color_channels_share_slider_input_and_cancel_without_committing_a_touch() {
    let red = Color::rgba(255, 0, 0, 255);
    let mut ui = TreeTester::render_with((320., 500.), red, |color, ui| {
        color_picker(color).show(ui);
    });
    let point = Point::center_of(ui.node_bounds(SemanticRole::Slider, "Hue"));
    for phase in [PointerPhase::Down, PointerPhase::Cancel] {
        ui.send_event(UiEvent::touch(phase, point, 1, true));
        ui.advance(Duration::from_millis(75));
        assert!(ui.frame_pending());
        ui.advance(Duration::from_millis(75));
        assert!(!ui.frame_pending());
        assert_eq!(ui.view().model, red);
    }
    ui.set_slider_value("Hue", 120.);
    assert_eq!(ui.view().model, Color::rgba(0, 255, 0, 255));
    ui.set_slider_value("Opacity", 0.5);
    assert_eq!(ui.view().model, Color::rgba(0, 255, 0, 128));
}
