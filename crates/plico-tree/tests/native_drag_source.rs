use plico::{DropAction, NativeDragEvent, NativeDragOptions, NativeDragOutcome, transfer::Data};
use plico_renderer::{
    EventResponse, Point, PointerButton, PointerEvent, PointerId, PointerPhase, PointerProperties,
    UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct App {
    remove: bool,
    dragging: bool,
    clicks: usize,
    outcomes: Vec<NativeDragOutcome>,
}

impl TreeView for App {
    fn show(&mut self, ui: &mut Ui<'_>) {
        if self.remove {
            return;
        }
        column().padding(10.).show(ui, |ui| {
            drag_area("Release notes")
                .size(130., 60.)
                .native_drag(Data::text("Release notes"), NativeDragOptions::default())
                .show(ui, |ui, response| {
                    self.dragging = response.dragging;
                    self.outcomes.extend(response.outcome);
                    if button("Details").size(90., 30.).show(ui).clicked() {
                        self.clicks += 1;
                    }
                });
        });
    }
}

fn pointer(test: &mut TreeTester<App>, phase: PointerPhase, x: f64, id: u32) -> EventResponse {
    test.source.dispatch(
        &mut test.text,
        UiEvent::Pointer(PointerEvent {
            phase,
            position: Point { x, y: 22. },
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
            modifiers: Default::default(),
            properties: PointerProperties {
                id: PointerId {
                    lo: id.into(),
                    hi: 0,
                },
                ..Default::default()
            },
        }),
    )
}

fn finish(test: &mut TreeTester<App>, id: u64, outcome: NativeDragOutcome) -> EventResponse {
    test.source.dispatch(
        &mut test.text,
        UiEvent::NativeDrag(NativeDragEvent::Finished { id, outcome }),
    )
}

#[test]
fn native_drag_preserves_clicks_and_transfers_press_once() {
    let mut test = TreeTester::with_viewport(App::default(), Size::new(220., 100.));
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
    let mut test = TreeTester::with_viewport(App::default(), Size::new(220., 100.));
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
    test.source.update(|app| app.remove = true);
    test.frame();
    assert!(!finish(&mut test, request.id, NativeDragOutcome::Canceled).handled);
    assert!(test.view().outcomes.is_empty());
    test.source.update(|app| app.remove = false);
    test.frame();
    pointer(&mut test, PointerPhase::Down, 22., 1);
    let request = pointer(&mut test, PointerPhase::Move, 30., 1)
        .start_native_drag
        .unwrap();
    finish(
        &mut test,
        request.id,
        NativeDragOutcome::Dropped(Some(DropAction::Link)),
    );
    assert!(matches!(
        &test.view().outcomes[..],
        [NativeDragOutcome::Failed(_)]
    ));
}
