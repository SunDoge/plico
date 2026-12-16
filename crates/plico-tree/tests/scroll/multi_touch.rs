use plico_renderer::{
    Point, PointerEvent, PointerId,
    PointerPhase::{self, *},
    PointerProperties, PointerType, UiEvent,
};
use plico_tree::{
    TreeTester,
    prelude::*,
    widgets::mobile::{ZoomState, zoomable},
};
#[derive(Default)]
struct Photo {
    zoom: ZoomState,
    clicks: usize,
}
impl TreeView for Photo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size(300., 200.).show(ui, |ui| {
            zoomable(ui, "Photo", &mut self.zoom, Default::default(), |ui| {
                if button("Overlay").size(300., 200.).show(ui).clicked() {
                    self.clicks += 1;
                }
            });
        });
    }
}
fn touch(ui: &mut TreeTester<Photo>, phase: PointerPhase, id: u32, x: f64) {
    ui.source.dispatch(
        &mut ui.text,
        UiEvent::Pointer(PointerEvent {
            phase,
            position: Point { x, y: 100. },
            button: (id == 1).then_some(plico_renderer::PointerButton::Primary),
            buttons: u32::from(matches!(phase, Down | Move)),
            modifiers: Default::default(),
            properties: PointerProperties {
                id: PointerId { lo: id, hi: 0 },
                primary: id == 1,
                pointer_type: PointerType::Touch,
                ..Default::default()
            },
        }),
    );
    ui.frame();
}

#[test]
fn pinch_cancels_child_and_keeps_the_remaining_contact() {
    let mut ui = TreeTester::with_viewport(Photo::default(), plico_tree::Size::new(300., 200.));
    touch(&mut ui, Down, 1, 100.);
    touch(&mut ui, Move, 1, 110.);
    touch(&mut ui, Down, 2, 150.);
    touch(&mut ui, Move, 2, 190.);
    assert_eq!(ui.view().zoom.scale, 2.);
    touch(&mut ui, Up, 1, 110.);
    touch(&mut ui, Down, 3, 150.);
    touch(&mut ui, Move, 3, 130.);
    assert_eq!(ui.view().zoom.scale, 3.);
    touch(&mut ui, Up, 3, 130.);
    touch(&mut ui, Up, 2, 190.);
    assert_eq!(ui.view().clicks, 0);
    touch(&mut ui, Down, 1, 150.);
    touch(&mut ui, Up, 1, 150.);
    assert_eq!(ui.view().clicks, 1);
}

#[test]
fn focus_loss_cancels_both_contacts() {
    let mut ui = TreeTester::with_viewport(Photo::default(), plico_tree::Size::new(300., 200.));
    touch(&mut ui, Down, 1, 100.);
    touch(&mut ui, Down, 2, 140.);
    for focused in [false, true] {
        ui.source.dispatch(&mut ui.text, UiEvent::Focus(focused));
        ui.frame();
    }
    touch(&mut ui, Down, 1, 100.);
    touch(&mut ui, Down, 3, 150.);
    touch(&mut ui, Move, 3, 200.);
    assert_eq!(ui.view().zoom.scale, 2.);
    touch(&mut ui, Cancel, 3, 200.);
    assert_eq!(ui.view().clicks, 0);
}

#[test]
fn native_pinch_reaches_parent_with_explicit_focal_point() {
    let mut ui = TreeTester::with_viewport(Photo::default(), plico_tree::Size::new(300., 200.));
    let pinch = UiEvent::Gesture(plico_renderer::GestureEvent::Pinch {
        position: Some(Point { x: 180., y: 100. }),
        delta: 1.,
        phase: plico_renderer::GesturePhase::Changed,
    });
    ui.source.dispatch(&mut ui.text, pinch.clone());
    ui.frame();
    assert_eq!(ui.view().zoom.scale, 2.);
    assert_eq!(ui.view().zoom.x, -30.);
    touch(&mut ui, Down, 1, 100.);
    touch(&mut ui, Down, 2, 150.);
    ui.source.dispatch(&mut ui.text, pinch);
    ui.frame();
    assert_eq!(ui.view().zoom.scale, 2.);
}
