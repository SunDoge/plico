use plico::{DropAction, NativeDragEvent, NativeDragOptions, NativeDragOutcome, transfer::Data};
use plico_renderer::{EventResponse, PointerEvent, PointerId, PointerProperties};
use plico_tree::testing::prelude::*;

#[derive(Default)]
struct App {
    remove: bool,
    dragging: bool,
    clicks: usize,
    outcomes: Vec<NativeDragOutcome>,
}

impl TreeView for App {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        if self.remove {
            return;
        }
        column().padding(10.).show(ui, |ui| {
            drag_area("Release notes").size(130., 60.)
                .native_drag(Data::text("Release notes"), NativeDragOptions::default()).show(ui, |ui, response| {
                    self.dragging = response.dragging;
                    self.outcomes.extend(response.outcome);
                    button("Details").size(90., 30.).on_click(|| self.clicks += 1).show(ui);
                });
        });
    }
}

fn pointer(test: &mut TreeTester<App>, phase: PointerPhase, x: f64, id: u32) -> EventResponse {
    test.dispatch_without_frame(UiEvent::Pointer(PointerEvent {
        phase,
        position: Point::new(x, 22.),
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
        modifiers: Default::default(),
        properties: PointerProperties {
            id: PointerId { lo: id, hi: 0 },
            ..Default::default()
        },
    }))
}

fn finish(test: &mut TreeTester<App>, id: u64, outcome: NativeDragOutcome) -> EventResponse {
    test.dispatch_without_frame(UiEvent::NativeDrag(NativeDragEvent::Finished {
        id,
        outcome,
    }))
}

#[test]
fn native_drag_preserves_clicks_and_transfers_press_once() {
    let mut test = TreeTester::with_viewport(App::default(), (220., 100.));
    pointer(&mut test, PointerPhase::Down, 22., 1);
    assert!(
        pointer(&mut test, PointerPhase::Move, 24., 1)
            .start_native_drag
            .is_none()
    );
    pointer(&mut test, PointerPhase::Up, 24., 1);
    assert_eq!(test.view().clicks, 1);

    pointer(&mut test, PointerPhase::Down, 22., 1);
    assert!(
        pointer(&mut test, PointerPhase::Move, 30., 2)
            .start_native_drag
            .is_none()
    );
    let request = pointer(&mut test, PointerPhase::Move, 30., 1)
        .start_native_drag
        .unwrap();
    assert!(test.view().dragging);
    assert_eq!(&*request.actions, &[DropAction::Copy]);
    assert_eq!(
        request.data.read(plico::transfer::TEXT).unwrap(),
        b"Release notes"
    );
    assert_eq!(request.preview.unwrap().bounds, [10, 10, 140, 70]);
    assert!(
        pointer(&mut test, PointerPhase::Move, 45., 1)
            .start_native_drag
            .is_none()
    );
    pointer(&mut test, PointerPhase::Up, 45., 1);
    assert_eq!(test.view().clicks, 1);

    assert!(!finish(&mut test, request.id + 1, NativeDragOutcome::Canceled).handled);
    assert!(test.view().dragging);
    let outcome = NativeDragOutcome::Dropped(Some(DropAction::Copy));
    assert!(finish(&mut test, request.id, outcome.clone()).handled);
    assert!(!test.view().dragging);
    assert!(!finish(&mut test, request.id, outcome.clone()).handled);
    assert_eq!(test.view().outcomes, [outcome]);
}

#[test]
fn canceled_press_and_removed_source_do_not_deliver_a_drag() {
    let mut test = TreeTester::with_viewport(App::default(), (220., 100.));
    pointer(&mut test, PointerPhase::Down, 22., 1);
    pointer(&mut test, PointerPhase::Cancel, 22., 1);
    assert!(
        pointer(&mut test, PointerPhase::Move, 30., 1)
            .start_native_drag
            .is_none()
    );

    pointer(&mut test, PointerPhase::Down, 22., 1);
    let request = pointer(&mut test, PointerPhase::Move, 30., 1)
        .start_native_drag
        .unwrap();
    test.update(|app| app.remove = true);
    assert!(!finish(&mut test, request.id, NativeDragOutcome::Canceled).handled);
    assert!(test.view().outcomes.is_empty());
    test.update(|app| app.remove = false);
    pointer(&mut test, PointerPhase::Down, 22., 1);
    let request = pointer(&mut test, PointerPhase::Move, 30., 1)
        .start_native_drag
        .unwrap();
    finish(
        &mut test,
        request.id,
        NativeDragOutcome::Dropped(Some(DropAction::Link)),
    );
    std::assert_matches!(&test.view().outcomes[..], [NativeDragOutcome::Failed(_)]);
}

#[test]
fn changing_drag_axis_constrains_motion_and_projected_snap_on_the_same_handle() {
    let mut ui = TreeTester::render_with(
        (240., 160.),
        (SpringDragState::default(), [0., 0.], false),
        |(state, target, horizontal), ui| {
            draggable_box("Handle")
                .when(*horizontal, |drag| drag.horizontal_only())
                .square(80.)
                .limits([0., 120.], [0., 70.])
                .show(ui, state, target, Some(&|[x, _]| [x, 55.]), |_| {});
        },
    );
    let id = ui.expect("Handle").id;
    ui.update(|view| view.model.2 = true);
    assert_eq!(ui.expect("Handle").id, id);
    for phase in [PointerPhase::Down, PointerPhase::Move, PointerPhase::Up] {
        let position = if phase == PointerPhase::Down {
            Point::new(10., 10.)
        } else {
            Point::new(30., 40.)
        };
        ui.advance(Duration::from_millis(16));
        ui.dispatch_event(UiEvent::mouse_drag(phase, position, Modifiers::empty()));
        if phase == PointerPhase::Move {
            assert_eq!(ui.view().model.0.shown(), [20., 0.]);
        }
    }
    assert_eq!(ui.view().model.1, [120., 0.]);
}
