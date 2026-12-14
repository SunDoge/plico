use plico::{Direction, Modifiers};
use plico_renderer::{Point, PointerButton, PointerEvent, PointerPhase, UiEvent};
use plico_tree::{TreeTester, prelude::*};

#[derive(Default)]
struct App {
    value: f64,
    rtl: bool,
    vertical: bool,
    outcome: ScrubResponse,
    history: Vec<(f64, f64)>,
}

impl TreeView for App {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        ui.provide(
            if self.rtl {
                Direction::Rtl
            } else {
                Direction::Ltr
            },
            |ui| {
                self.outcome = scrub_area(&mut self.value, -10.0..=10., 0.1)
                    .vertical(self.vertical)
                    .size(120., 40.)
                    .show(ui, |ui| text("Width").show(ui));
                self.history.extend(self.outcome.committed);
            },
        );
    }
}

fn send(t: &mut TreeTester<App>, phase: PointerPhase, x: f64, modifiers: Modifiers) {
    t.source.dispatch(
        &mut t.text,
        UiEvent::Pointer(PointerEvent {
            phase,
            position: Point { x, y: x },
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
            modifiers,
            properties: Default::default(),
        }),
    );
    t.frame();
}

#[test]
fn drag_accumulates_fractional_steps_and_commits_once() {
    let mut t = TreeTester::new(App::default());
    send(&mut t, PointerPhase::Down, 10., Modifiers::empty());
    assert!(t.view().outcome.dragging);
    send(&mut t, PointerPhase::Move, 11., Modifiers::empty());
    assert_eq!(t.view().value, 0.);
    send(&mut t, PointerPhase::Move, 12., Modifiers::empty());
    assert_eq!(t.view().value, 0.1);
    send(&mut t, PointerPhase::Move, 14., Modifiers::SHIFT);
    assert_eq!(t.view().value, 1.1);
    send(&mut t, PointerPhase::Move, 34., Modifiers::ALT);
    assert_eq!(t.view().value, 1.2);
    send(&mut t, PointerPhase::Up, 34., Modifiers::empty());
    assert_eq!(t.view().history, [(0., 1.2)]);
    assert!(!t.view().outcome.dragging);
}

#[test]
fn reversing_at_a_bound_and_cancelling_work_in_both_axes() {
    for vertical in [true, false] {
        let mut t = TreeTester::new(App {
            rtl: !vertical,
            vertical,
            value: 9.9,
            ..App::default()
        });
        send(&mut t, PointerPhase::Down, 10., Modifiers::empty());
        send(&mut t, PointerPhase::Move, -10., Modifiers::empty());
        assert_eq!(t.view().value, 10.);
        send(&mut t, PointerPhase::Move, -6., Modifiers::empty());
        assert_eq!(t.view().value, 9.8);
        send(&mut t, PointerPhase::Cancel, -6., Modifiers::empty());
        assert_eq!(t.view().value, 9.9);
        assert!(t.view().history.is_empty());
    }
}
