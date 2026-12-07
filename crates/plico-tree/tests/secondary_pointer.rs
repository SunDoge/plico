use std::{cell::RefCell, rc::Rc};

use plico::ViewInput;
use plico_renderer::{Modifiers, Point, PointerButton, PointerEvent, PointerPhase, UiEvent};
use plico_tree::{TreeTester, prelude::*};

#[derive(Default)]
struct Demo {
    raw: Rc<RefCell<Vec<bool>>>,
    clicks: usize,
    secondary_clicks: usize,
    button_visible: bool,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let events = self.raw.clone();
        row().gap(50.).show(ui, |ui| {
            if self.button_visible {
                let response = button("Target").secondary_clicks().size(100., 44.).show(ui);
                self.clicks += usize::from(response.clicked());
                self.secondary_clicks += usize::from(response.secondary_clicked());
            }
            game_surface(
                ui,
                "Game",
                100.,
                60.,
                move |event| {
                    if let ViewInput::PointerButton {
                        button: Some(1),
                        down,
                        ..
                    } = event
                    {
                        events.borrow_mut().push(down);
                        return true;
                    }
                    false
                },
                |_, _| {},
            );
        });
    }
}

#[test]
fn raw_secondary_events_reach_widgets_and_secondary_clicks_keep_primary_capture() {
    let mut ui = TreeTester::new(Demo {
        button_visible: true,
        ..Default::default()
    });
    let send = |ui: &mut TreeTester<Demo>, label, phase, button| {
        let [left, top, right, bottom] = ui.find(label).unwrap().bounds;
        ui.source.dispatch(
            &mut ui.text,
            UiEvent::Pointer(PointerEvent {
                phase,
                button: Some(button),
                position: Point {
                    x: f64::from((left + right) * 0.5),
                    y: f64::from((top + bottom) * 0.5),
                },
                buttons: 0,
                modifiers: Modifiers::empty(),
                properties: Default::default(),
            }),
        );
        ui.frame();
    };
    let (primary, secondary) = (PointerButton::Primary, PointerButton::Secondary);
    let (down, up) = (PointerPhase::Down, PointerPhase::Up);
    send(&mut ui, "Target", down, primary);
    send(&mut ui, "Game", down, secondary);
    send(&mut ui, "Target", up, secondary);
    assert_eq!(*ui.view().raw.borrow(), [true, false]);
    assert_eq!(ui.view().clicks, 0);
    send(&mut ui, "Target", up, primary);
    assert_eq!(ui.view().clicks, 1);

    send(&mut ui, "Target", down, secondary);
    send(&mut ui, "Target", up, secondary);
    assert_eq!(ui.view().secondary_clicks, 1);
    assert_eq!(ui.view().clicks, 1);

    send(&mut ui, "Target", down, secondary);
    ui.source.update(|view| view.button_visible = false);
    ui.frame();
    ui.source.update(|view| view.button_visible = true);
    ui.frame();
    send(&mut ui, "Target", up, secondary);
    assert_eq!(ui.view().secondary_clicks, 1);
}
