use plico::{InputNavigation, prelude::*};
use plico_renderer::{ImeEvent, SemanticRole, UiEvent};
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};

struct SearchDemo {
    text: String,
    other: String,
    changes: usize,
    submits: usize,
    navigation: Option<InputNavigation>,
    requested: bool,
}

impl HostView for SearchDemo {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        text_input_string(cx, "Other input", &mut self.other)
            .width(230.)
            .response();
        let response = search_box(cx, "Search mail", &mut self.text)
            .width(260.)
            .navigation(true)
            .request_focus(std::mem::take(&mut self.requested))
            .response();
        self.changes += usize::from(response.changed());
        self.submits += usize::from(response.submitted());
        if let Some(navigation) = response.navigation() {
            self.navigation = Some(navigation);
        }
        button(cx).text("After");
    }
}

fn demo() -> Tester<SearchDemo> {
    Tester::new(
        SearchDemo {
            text: "invoice".into(),
            other: String::new(),
            changes: 0,
            submits: 0,
            navigation: None,
            requested: false,
        },
        430,
        260,
    )
    .unwrap()
}

#[test]
fn the_clear_button_restores_editor_focus_without_adding_a_tab_stop() {
    let mut ui = demo();
    let editor = ui
        .get_by_role(SemanticRole::TextInput, "Search mail")
        .unwrap();
    assert!(editor.states.search);
    assert_eq!(editor.value.as_deref(), Some("invoice"));
    assert!(
        !ui.get_by_role(SemanticRole::TextInput, "Other input")
            .unwrap()
            .states
            .search
    );
    ui.key("Tab").unwrap();
    ui.key("Tab").unwrap();
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    ui.key("Tab").unwrap();
    assert_eq!(
        ui.snapshot().focus,
        Some(ui.get_by_role(SemanticRole::Button, "After").unwrap().id)
    );

    ui.click("Clear search").unwrap();
    assert!(ui.view().text.is_empty());
    assert_eq!(ui.view().changes, 1);
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    assert!(
        ui.get_by_role(SemanticRole::Button, "Clear search")
            .is_err()
    );
    ui.execute(Command::Text {
        text: "receipts".into(),
    })
    .unwrap();
    assert_eq!(ui.view().text, "receipts");
}

#[test]
fn the_magnifier_and_an_explicit_request_focus_the_native_editor() {
    let mut ui = demo();
    let editor = ui
        .get_by_role(SemanticRole::TextInput, "Search mail")
        .unwrap();
    let [left, top, _, bottom] = editor.bounds;
    let y = f64::from((top + bottom) / 2.);
    ui.press_at(f64::from(left - 12.), y).unwrap();
    ui.release_at(f64::from(left - 12.), y).unwrap();
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    ui.key("ArrowDown").unwrap();
    assert_eq!(ui.view().navigation, Some(InputNavigation::Next));
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().submits, 1);

    ui.click("After").unwrap();
    ui.update_view(|view| view.requested = true).unwrap();
    assert_eq!(ui.snapshot().focus, Some(editor.id));
}

struct SearchDialog {
    dialog: ModalState,
    query: String,
    changes: usize,
}

impl HostView for SearchDialog {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        modal(cx, &mut self.dialog)
            .title("Find mail")
            .motion(Motion::None)
            .children(|cx| {
                let response = search_box(cx, "Search", &mut self.query)
                    .width(280.)
                    .autofocus(true)
                    .response();
                self.changes += usize::from(response.changed());
            });
    }
}

#[test]
fn escape_cancels_ime_then_clears_search_then_reaches_the_dialog() {
    let mut dialog = ModalState::default();
    dialog.open();
    let mut ui = Tester::new(
        SearchDialog {
            dialog,
            query: "invoice".into(),
            changes: 0,
        },
        470,
        290,
    )
    .unwrap();
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "预".into(),
        cursor: None,
    }))
    .unwrap();
    ui.key("Escape").unwrap();
    assert_eq!(ui.view().query, "invoice");
    assert!(ui.view().dialog.is_open());
    ui.key("Escape").unwrap();
    assert!(ui.view().query.is_empty());
    assert!(ui.view().dialog.is_open());
    assert_eq!(ui.view().changes, 1);
    ui.key("Escape").unwrap();
    assert!(!ui.view().dialog.is_open());
}
