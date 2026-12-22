use plico_renderer::{
    Modifiers, Point, PointerPhase, SemanticAction, SemanticRole, UiEvent, WheelDeltaMode,
};
use plico_tree::testing::TestView;
use plico_tree::{
    Size, TreeTester,
    prelude::*,
    widgets::ScrollAxis::{Horizontal, Vertical},
};

struct Demo {
    count: usize,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            scroll().size(240., 180.).show(ui, |ui| {
                for index in 0..self.count {
                    button(format!("Item {index}"))
                        .key(index)
                        .height(40.)
                        .shrink(0.)
                        .show(ui);
                }
            });
        });
    }
}

fn wheel(position: Point, delta: [f64; 2]) -> UiEvent {
    UiEvent::scroll(position, delta, WheelDeltaMode::Pixel)
}

#[test]
fn wheel_moves_without_relayout_and_keyboard_focus_reveals_clipped_items() {
    let mut ui = TreeTester::with_viewport(Demo { count: 20 }, Size::new(400., 300.));
    let point = Point { x: 20., y: 20. };
    assert!(ui.dispatch_event(wheel(point, [0., 64.])).handled);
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
        let event = UiEvent::mouse_drag(phase, Point { x: thumb.x, y }, Modifiers::empty());
        assert!(ui.source.dispatch(&mut ui.text, event).handled);
        ui.frame();
    }
    assert!(ui.scroll_offsets(Vertical)[0] > 64.);

    let target = ui.node_id(SemanticRole::Button, "Item 19");
    ui.perform_action(SemanticAction::Focus { target });
    let semantics = ui.semantics();
    assert_eq!(semantics.focus, Some(target));
    let last = semantics.expect_node(SemanticRole::Button, "Item 19");
    assert!(
        last.bounds[1] >= 0. && last.bounds[3] <= 180.,
        "last={:?}, offsets={:?}",
        last.bounds,
        ui.scroll_offsets(Vertical)
    );

    ui.source.update(|view| view.count = 1);
    ui.frame();
    assert_eq!(ui.scroll_offsets(Vertical), [0.]);
    assert!(ui.source.focused().is_none());
    assert!(
        !ui.source
            .dispatch(&mut ui.text, wheel(point, [0., f64::NAN]))
            .handled
    );
    assert!(
        !ui.source
            .dispatch(&mut ui.text, wheel(point, [0., 500.]))
            .handled
    );
}

#[test]
fn nested_ports_chain_remaining_wheel_delta_to_ancestors() {
    struct Nested(f32);
    impl TreeView for Nested {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                scroll().size(240., 180.).show(ui, |ui| {
                    box_().height(100.).show(ui);
                    column().size(220., 120.).scale(self.0).show(ui, |ui| {
                        scroll().size_full().show(ui, |ui| {
                            for index in 0..10 {
                                box_().key(index).height(40.).show(ui);
                            }
                        });
                    });
                    box_().height(300.).show(ui);
                });
            });
        }
    }

    for scale in [1., 0.5] {
        let mut ui = TreeTester::with_viewport(Nested(scale), Size::new(400., 300.));
        let point = Point { x: 90., y: 155. };
        let delta = 280. * f64::from(scale) + 40.;
        assert!(ui.dispatch_event(wheel(point, [0., delta])).handled);
        assert_eq!(ui.scroll_offsets(Vertical), [40., 280.]);
        assert_eq!(ui.source.tree.last_layout_runs(), 0);

        let point = Point { y: 115., ..point };
        assert!(ui.dispatch_event(wheel(point, [0., 1000.])).handled);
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
    struct Nested(plico::Direction);
    impl TreeView for Nested {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                scroll().size(240., 180.).show(ui, |ui| {
                    box_().height(70.).show(ui);
                    scroll()
                        .axis(Horizontal)
                        .direction(self.0)
                        .size(220., 120.)
                        .show(ui, |ui| {
                            box_().width(420.).height(80.).show(ui);
                        });
                    box_().height(300.).show(ui);
                });
            });
        }
    }

    for direction in [plico::Direction::Ltr, plico::Direction::Rtl] {
        let sign = if direction == plico::Direction::Ltr {
            1.
        } else {
            -1.
        };
        let mut ui = TreeTester::with_viewport(Nested(direction), Size::new(400., 300.));
        let point = Point { x: 100., y: 100. };
        let UiEvent::Wheel(mut event) = wheel(point, [50. * sign, 45.]) else {
            unreachable!();
        };
        event.modifiers = Modifiers::SHIFT;
        assert!(ui.dispatch_event(UiEvent::Wheel(event)).handled);
        assert_eq!(ui.scroll_offsets(Horizontal), [50.]);
        assert_eq!(ui.scroll_offsets(Vertical), [45.]);

        event.delta_x = 0.;
        event.delta_y = 30. * sign;
        assert!(ui.dispatch_event(UiEvent::Wheel(event)).handled);
        assert_eq!(ui.scroll_offsets(Horizontal), [80.]);
        assert_eq!(ui.scroll_offsets(Vertical), [45.]);
        assert_eq!(ui.source.tree.last_layout_runs(), 0);
    }
}

#[test]
fn wheel_targets_the_visible_nested_port_after_a_long_flow_scrolls() {
    let view = TestView(|ui| {
        scroll().size(240., 180.).show(ui, |ui| {
            for i in 0..40 {
                scroll().key(i).size(160., 60.).show(ui, |ui| {
                    box_().height(200.).show(ui);
                });
            }
        });
    });
    let mut ui = TreeTester::with_viewport(view, Size::new(400., 300.));
    for (x, y, delta) in [(200., 20., 1200.), (40., 60., 25.)] {
        assert!(
            ui.dispatch_event(wheel(Point { x, y }, [0., delta]))
                .handled
        );
    }
    let mut expected = vec![0.; 41];
    expected[0] = 1200.;
    expected[1 + 21] = 25.;
    assert_eq!(ui.scroll_offsets(Vertical), expected);
}

#[test]
fn changing_content_height_does_not_reverse_a_thumb_drag() {
    let mut ui = TreeTester::with_viewport(Demo { count: 20 }, Size::new(400., 300.));
    ui.dispatch_event(wheel(Point { x: 20., y: 20. }, [0., 240.]));
    let thumb = crate::painted_thumb(&ui.scene, Vertical)
        .unwrap()
        .0
        .center();
    let drag = |phase, dy| {
        UiEvent::mouse_drag(
            phase,
            Point {
                x: thumb.x,
                y: thumb.y + dy,
            },
            Modifiers::empty(),
        )
    };
    assert!(ui.dispatch_event(drag(PointerPhase::Down, 0.)).handled);
    ui.dispatch_event(drag(PointerPhase::Move, -5.));
    let before = ui.scroll_offsets(Vertical)[0];
    assert!(before < 240.);
    ui.source.update(|view| view.count += 2);
    ui.frame();
    ui.dispatch_event(drag(PointerPhase::Move, -6.));
    let after = ui.scroll_offsets(Vertical)[0];
    assert!(
        after < before && after > before - 10.,
        "{before} -> {after}"
    );
    ui.source.update(|view| view.count -= 2);
    ui.frame();
    ui.dispatch_event(drag(PointerPhase::Move, -6.));
    assert_eq!(ui.scroll_offsets(Vertical)[0], after);
    ui.dispatch_event(drag(PointerPhase::Up, -6.));
}
