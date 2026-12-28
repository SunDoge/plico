use plico_renderer::{
    Point,
    PointerPhase::{self, *},
    UiEvent,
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
                button("Overlay")
                    .size(300., 200.)
                    .on_click(|| self.clicks += 1)
                    .show(ui);
            });
        });
    }
}
fn touch(ui: &mut TreeTester<Photo>, phase: PointerPhase, id: u32, x: f64) {
    ui.dispatch_event(UiEvent::touch(phase, Point::new(x, 100.), id, id == 1));
}

#[test]
fn pinch_cancels_child_and_keeps_the_remaining_contact() {
    let mut ui = TreeTester::with_viewport(Photo::default(), (300., 200.));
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
    let mut ui = TreeTester::with_viewport(Photo::default(), (300., 200.));
    touch(&mut ui, Down, 1, 100.);
    touch(&mut ui, Down, 2, 140.);
    for focused in [false, true] {
        ui.dispatch_event(UiEvent::Focus(focused));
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
    let mut ui = TreeTester::with_viewport(Photo::default(), (300., 200.));
    let pinch = UiEvent::Gesture(plico_renderer::GestureEvent::Pinch {
        position: Some(Point::new(180., 100.)),
        delta: 1.,
        phase: plico_renderer::GesturePhase::Changed,
    });
    ui.dispatch_event(pinch.clone());
    assert_eq!(ui.view().zoom.scale, 2.);
    assert_eq!(ui.view().zoom.x, -30.);
    touch(&mut ui, Down, 1, 100.);
    touch(&mut ui, Down, 2, 150.);
    ui.dispatch_event(pinch);
    assert_eq!(ui.view().zoom.scale, 2.);
}

#[test]
fn trackpad_pan_uses_the_original_pane_after_mouse_moves() {
    let mut ui = TreeTester::render_with(
        (400., 160.),
        [ZoomState {
            scale: 2.,
            ..Default::default()
        }; 2],
        |state: &mut [ZoomState; 2], ui| {
            row().size(400., 160.).show(ui, |ui| {
                for (label, pane) in ["Left", "Right"].into_iter().zip(state) {
                    zoomable(ui, label, pane, Default::default(), |ui| {
                        button("Photo").size(200., 160.).show(ui);
                    });
                }
            });
        },
    );
    let mut dispatch = |event| {
        ui.dispatch_event(event);
    };
    let point = Point::new(100., 70.);
    let pan = |phase, delta_x| {
        UiEvent::Gesture(plico_renderer::GestureEvent::Pan {
            position: Some(point),
            delta_x,
            delta_y: 0.,
            phase,
        })
    };
    use plico_renderer::GesturePhase::{Changed, Ended, Started};
    dispatch(UiEvent::mouse_move(point));
    dispatch(pan(Started, 0.));
    dispatch(UiEvent::mouse_move(Point::new(300., 70.)));
    dispatch(pan(Changed, 20.));
    dispatch(pan(Ended, 0.));
    assert_eq!(ui.view().model.map(|pane| pane.x), [20., 0.]);
}
