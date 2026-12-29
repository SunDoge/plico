use plico_tree::testing::prelude::*;
use plico_tree::widgets::ScrollAxis::{Horizontal, Vertical};

#[rustfmt::skip]
fn item_list(count: &mut usize, ui: &mut Ui<'_>) {
    column().align(Align::Start).show(ui, |ui| {
        scroll().size(240., 180.).show(ui, |ui| {
            for index in 0..*count {
                button(format!("Item {index}")).key(index).height(40.).shrink(0.).show(ui);
            }
        });
    });
}

fn wheel(position: Point, delta: [f64; 2]) -> UiEvent {
    UiEvent::scroll_pixels(position, delta)
}

#[test]
fn wheel_moves_without_relayout_and_keyboard_focus_reveals_clipped_items() {
    let mut ui = TreeTester::render_with((400., 300.), 20, item_list);
    let point = Point::new(20., 20.);
    ui.dispatch_event(wheel(point, [0., 64.])).assert_handled();
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.scroll_offsets(Vertical), [64.]);

    let thumb = crate::painted_thumb(&ui.scene, Vertical)
        .unwrap()
        .0
        .center();
    for (phase, y) in [
        (PointerPhase::Down, thumb.y),
        (PointerPhase::Move, thumb.y + 20.),
        (PointerPhase::Up, thumb.y + 20.),
    ] {
        let event = UiEvent::mouse_drag(phase, Point::new(thumb.x, y), Modifiers::empty());
        ui.dispatch_without_frame(event).assert_handled();
        ui.frame();
    }
    assert!(ui.scroll_offsets(Vertical)[0] > 64.);

    let target = ui.node_id(SemanticRole::Button, "Item 19");
    ui.focus(target);
    let semantics = ui.semantics();
    assert_eq!(semantics.focus, Some(target));
    let last = semantics.expect_node(SemanticRole::Button, "Item 19");
    assert!(
        last.bounds[1] >= 0. && last.bounds[3] <= 180.,
        "last={:?}, offsets={:?}",
        last.bounds,
        ui.scroll_offsets(Vertical)
    );

    ui.set_model(1);
    assert_eq!(ui.scroll_offsets(Vertical), [0.]);
    assert!(ui.source.focused().is_none());
    assert!(
        !ui.dispatch_without_frame(wheel(point, [0., f64::NAN]))
            .handled
    );
    assert!(!ui.dispatch_without_frame(wheel(point, [0., 500.])).handled);
}

#[test]
fn nested_ports_chain_remaining_wheel_delta_to_ancestors() {
    for scale in [1., 0.5] {
        let mut ui = TreeTester::render_with((400., 300.), scale, |state: &mut f32, ui| {
            column().align(Align::Start).show(ui, |ui| {
                scroll().size(240., 180.).show(ui, |ui| {
                    box_().height(100.).show(ui);
                    column().size(220., 120.).scale(*state).show(ui, |ui| {
                        scroll().size_full().show(ui, |ui| {
                            for index in 0..10 {
                                box_().key(index).height(40.).show(ui);
                            }
                        });
                    });
                    box_().height(300.).show(ui);
                });
            });
        });
        let point = Point::new(90., 155.);
        let delta = 280. * f64::from(scale) + 40.;
        ui.dispatch_event(wheel(point, [0., delta]))
            .assert_handled();
        assert_eq!(ui.scroll_offsets(Vertical), [40., 280.]);
        assert_eq!(ui.source.tree.last_layout_runs(), 0);

        let point = Point { y: 115., ..point };
        ui.dispatch_event(wheel(point, [0., 1000.]))
            .assert_handled();
        let ports = ui.scroll_viewports(Vertical);
        assert_eq!(ports.len(), 2);
        for (_, offset, range) in ports {
            assert_eq!(offset, range);
            assert!(range > 0.);
        }
        assert_eq!(ui.source.tree.last_layout_runs(), 0);
    }
}

#[test]
fn nested_ports_share_diagonal_input_without_shifting_the_remaining_axis() {
    for direction in [Direction::Ltr, Direction::Rtl] {
        let sign = if direction == Direction::Ltr { 1. } else { -1. };
        let mut ui =
            TreeTester::render_with((400., 300.), direction, |state: &mut Direction, ui| {
                column().align(Align::Start).show(ui, |ui| {
                    scroll().size(240., 180.).show(ui, |ui| {
                        box_().height(70.).show(ui);
                        scroll()
                            .axis(Horizontal)
                            .direction(*state)
                            .size(220., 120.)
                            .child(box_().size(420., 80.))
                            .show(ui);
                        box_().height(300.).show(ui);
                    });
                });
            });
        let point = Point::new(100., 100.);
        let UiEvent::Wheel(mut event) = wheel(point, [50. * sign, 45.]) else {
            unreachable!();
        };
        event.modifiers = Modifiers::SHIFT;
        ui.dispatch_event(UiEvent::Wheel(event)).assert_handled();
        assert_eq!(ui.scroll_offsets(Horizontal), [50.]);
        assert_eq!(ui.scroll_offsets(Vertical), [45.]);

        event.delta_x = 0.;
        event.delta_y = 30. * sign;
        ui.dispatch_event(UiEvent::Wheel(event)).assert_handled();
        assert_eq!(ui.scroll_offsets(Horizontal), [80.]);
        assert_eq!(ui.scroll_offsets(Vertical), [45.]);
        assert_eq!(ui.source.tree.last_layout_runs(), 0);
    }
}

#[test]
fn wheel_targets_the_visible_nested_port_after_a_long_flow_scrolls() {
    let mut ui = TreeTester::render((400., 300.), |ui| {
        scroll().size(240., 180.).show(ui, |ui| {
            for i in 0..40 {
                scroll()
                    .key(i)
                    .size(160., 60.)
                    .child(box_().height(200.))
                    .show(ui);
            }
        });
    });
    for (x, y, delta) in [(200., 20., 1200.), (40., 60., 25.)] {
        ui.dispatch_event(wheel(Point { x, y }, [0., delta]))
            .assert_handled();
    }
    let mut expected = vec![0.; 41];
    expected[0] = 1200.;
    expected[1 + 21] = 25.;
    assert_eq!(ui.scroll_offsets(Vertical), expected);
}

#[test]
fn changing_content_height_does_not_reverse_a_thumb_drag() {
    let mut ui = TreeTester::render_with((400., 300.), 20, item_list);
    ui.dispatch_event(wheel(Point::new(20., 20.), [0., 240.]));
    let thumb = crate::painted_thumb(&ui.scene, Vertical)
        .unwrap()
        .0
        .center();
    let drag = |phase, dy| {
        UiEvent::mouse_drag(phase, Point::new(thumb.x, thumb.y + dy), Modifiers::empty())
    };
    ui.dispatch_event(drag(PointerPhase::Down, 0.))
        .assert_handled();
    ui.dispatch_event(drag(PointerPhase::Move, -5.));
    let before = ui.scroll_offsets(Vertical)[0];
    assert!(before < 240.);
    ui.update(|view| view.model += 2);
    ui.dispatch_event(drag(PointerPhase::Move, -6.));
    let after = ui.scroll_offsets(Vertical)[0];
    assert!(
        after < before && after > before - 10.,
        "{before} -> {after}"
    );
    ui.update(|view| view.model -= 2);
    ui.dispatch_event(drag(PointerPhase::Move, -6.));
    assert_eq!(ui.scroll_offsets(Vertical)[0], after);
    ui.dispatch_event(drag(PointerPhase::Up, -6.));
}
