//! Escape dismisses the alert and a click outside it does nothing.
use plico::prelude::*;
use plico::widgets::{ALERT_DISMISSED, alert_dialog};
use plico_renderer::{
    FrameSource, KeyEvent, KeyLocation, KeyPhase, Modifiers, Point, PointerButton, PointerEvent,
    PointerPhase, PointerProperties, SemanticRole, TextContext, UiEvent,
};
use plico_runtime::{HostView, Source};

#[derive(Default)]
struct Demo {
    alert: ModalState,
    deleted: usize,
    dismissed: usize,
}

impl HostView for Demo {
    fn show(&mut self, cx: &mut UiContext) {
        match alert_dialog(
            cx,
            &mut self.alert,
            "Delete notes?",
            "You can't undo this.",
            &["Cancel", "Delete"],
        ) {
            1 => self.deleted += 1,
            ALERT_DISMISSED => self.dismissed += 1,
            _ => {}
        }
    }
}

fn key(value: &str) -> UiEvent {
    UiEvent::Key(KeyEvent {
        phase: KeyPhase::Down,
        key: value.into(),
        code: value.into(),
        key_without_modifiers: value.into(),
        text: None,
        text_with_all_modifiers: None,
        location: KeyLocation::Standard,
        modifiers: Modifiers::empty(),
        repeat: false,
        synthetic: false,
    })
}

fn pointer(phase: PointerPhase, x: f64, y: f64) -> UiEvent {
    UiEvent::Pointer(PointerEvent {
        phase,
        position: Point { x, y },
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        buttons: u32::from(phase == PointerPhase::Down),
        modifiers: Modifiers::empty(),
        properties: PointerProperties::default(),
    })
}

#[test]
fn alert_dialog_is_an_alert_and_escape_dismisses_it() {
    let mut source = Source::new(Demo::default());
    let mut text = TextContext::new();
    source.update(|view| view.alert.open());
    source.build_frame(&mut text, 720, 520);
    let semantics = source.semantics();
    assert!(
        semantics
            .node_by_role(SemanticRole::AlertDialog, "Delete notes?", None)
            .is_some(),
        "the panel is an alert dialog named by its title"
    );
    assert_eq!(source.view().dismissed, 0);

    source.handle_event(key("Escape"));
    source.build_frame(&mut text, 720, 520);
    assert_eq!(source.view().dismissed, 1);
    assert!(!source.view().alert.is_open());
    assert_eq!(source.view().deleted, 0);
}

#[test]
fn clicking_outside_the_alert_does_nothing() {
    let mut source = Source::new(Demo::default());
    let mut text = TextContext::new();
    source.update(|view| view.alert.open());
    source.build_frame(&mut text, 720, 520);
    source.handle_event(pointer(PointerPhase::Down, 4., 4.));
    source.handle_event(pointer(PointerPhase::Up, 4., 4.));
    source.build_frame(&mut text, 720, 520);
    assert_eq!(source.view().dismissed, 0);
    assert_eq!(source.view().deleted, 0);
    assert!(source.view().alert.is_open(), "the alert still asks");
}

#[test]
fn default_action_focuses_once_and_closing_returns_focus_to_the_opener() {
    use plico_runtime::testing::Tester;

    #[derive(Default)]
    struct Confirm {
        alert: ModalState,
        actions: Vec<i32>,
    }
    impl HostView for Confirm {
        fn show(&mut self, cx: &mut UiContext) {
            if button(cx).text("Ask").clicked() {
                self.alert.open();
            }
            let result = alert_dialog(
                cx,
                &mut self.alert,
                "Save changes?",
                "The file was edited.",
                &["Cancel", "Save"],
            );
            if result != -1 {
                self.actions.push(result);
            }
        }
    }
    let mut ui = Tester::new(Confirm::default(), 480, 340).unwrap();
    ui.click("Ask").unwrap();
    let panel = ui
        .get_by_role(SemanticRole::AlertDialog, "Save changes?")
        .unwrap();
    assert_eq!(
        panel.described_by,
        [ui.find("The file was edited.").unwrap().id]
    );
    assert_eq!(ui.snapshot().focus, Some(ui.find("Save").unwrap().id));
    ui.key("Tab").unwrap();
    assert_eq!(ui.snapshot().focus, Some(ui.find("Cancel").unwrap().id));
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().actions, [0]);
    assert_eq!(ui.snapshot().focus, Some(ui.find("Ask").unwrap().id));
    ui.click("Ask").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().actions, [0, 1]);
}

#[test]
fn alert_width_follows_its_actions_and_wraps_them_inside_narrow_windows() {
    use plico_runtime::testing::Tester;
    struct Alert {
        state: ModalState,
        buttons: &'static [&'static str],
    }
    impl HostView for Alert {
        fn show(&mut self, cx: &mut UiContext) {
            alert_dialog(
                cx,
                &mut self.state,
                "Quit?",
                "One message long enough that it wraps onto lines of its own in the alert rather than widening it to the whole window.",
                self.buttons,
            );
        }
    }
    let actions = &["Cancel", "Shut Them Down", "Keep Running"][..];
    for (width, labels) in [
        (900, &["Cancel", "Delete"][..]),
        (900, actions),
        (300, actions),
        (
            200,
            &[
                "Cancel",
                "An extremely long action that cannot fit on a single row",
            ][..],
        ),
    ] {
        let mut state = ModalState::default();
        state.open();
        let ui = Tester::new(
            Alert {
                state,
                buttons: labels,
            },
            width,
            520,
        )
        .unwrap();
        let panel = ui
            .get_by_role(SemanticRole::AlertDialog, "Quit?")
            .unwrap()
            .bounds;
        let buttons: Vec<_> = labels
            .iter()
            .map(|label| ui.get_by_role(SemanticRole::Button, label).unwrap().bounds)
            .collect();
        let panel_width = panel[2] - panel[0];
        for b in &buttons {
            assert!(
                b[0] >= panel[0] && b[2] <= panel[2] + 0.5 && b[3] <= panel[3] + 0.5,
                "button {b:?} outside {panel:?}"
            );
        }
        if width <= 300 {
            assert!((panel_width - (width as f32 - 40.)).abs() < 1.);
            assert!(buttons[0][3] <= buttons.last().unwrap()[1], "{buttons:?}");
        } else {
            assert_eq!(buttons[0][1], buttons.last().unwrap()[1]);
            if labels.len() == 2 {
                assert!((panel_width - 300.).abs() < 1.);
            } else {
                assert!(
                    panel_width > 300. && panel_width < 600.,
                    "width {panel_width}"
                );
            }
        }
    }
}
