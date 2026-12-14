use plico_renderer::{ImeEvent, UiEvent};
use plico_tree::{TreeTester, prelude::*};

#[derive(Default)]
struct Form {
    code: String,
    completed: usize,
    letters: bool,
}

impl TreeView for Form {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let r = one_time_code_input("Passcode", &mut self.code)
            .alphanumeric(self.letters)
            .autofocus(true)
            .show(ui);
        self.completed += usize::from(r.completed);
    }
}

fn send(ui: &mut TreeTester<Form>, e: UiEvent) {
    ui.source.dispatch(&mut ui.text, e);
    ui.frame();
}

#[test]
fn paste_overwrite_and_ime_share_one_editable_value() {
    let mut ui = TreeTester::new(Form::default());
    use plico_renderer::{FrameSource, WidgetImePurpose};
    assert_eq!(
        ui.source.ime_state().unwrap().purpose,
        WidgetImePurpose::OneTimeCode { numeric: true }
    );
    send(&mut ui, UiEvent::Paste("１２3-4a5".into()));
    assert_eq!(ui.view().code, "12345");
    send(
        &mut ui,
        UiEvent::Ime(ImeEvent::Preedit {
            text: "６".into(),
            cursor: None,
        }),
    );
    assert_eq!(ui.view().completed, 0);
    send(&mut ui, UiEvent::Ime(ImeEvent::Commit("６".into())));
    assert_eq!(ui.view().code, "123456");
    assert_eq!(ui.view().completed, 1);
    ui.press_key("ArrowLeft");
    send(&mut ui, UiEvent::TextInput("9".into()));
    assert_eq!(ui.view().code, "123496");
    assert_eq!(ui.view().completed, 1);
    send(&mut ui, UiEvent::Paste("765 4321".into()));
    assert_eq!(ui.view().code, "765432");
    assert_eq!(ui.view().completed, 2);
}

#[test]
fn external_value_does_not_trigger_completion_and_pointer_targets_a_slot() {
    let mut ui = TreeTester::new(Form {
        code: "ＡBc123".into(),
        letters: true,
        ..Form::default()
    });
    assert_eq!(ui.view().code, "ABc123");
    assert_eq!(ui.view().completed, 0);
    ui.click_point(15., 30.);
    send(&mut ui, UiEvent::TextInput("Ｗ".into()));
    assert_eq!(ui.view().code, "WBc123");
}

#[test]
fn grouped_code_is_one_named_input_and_targets_the_same_slot_after_each_separator() {
    struct Grouped(String);
    impl TreeView for Grouped {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            one_time_code_input("", &mut self.0).group_size(2).show(ui);
        }
    }
    let mut ui = TreeTester::new(Grouped("123456".into()));
    ui.resize(300, 66);
    ui.frame();
    let snap = ui.semantics();
    let named: Vec<_> = snap
        .nodes
        .iter()
        .filter_map(|n| n.label.as_deref())
        .filter(|s| !s.is_empty())
        .collect();
    assert_eq!(named, ["6-digit code"]);
    ui.click_point(219., 30.);
    ui.type_text("9");
    assert_eq!(ui.view().0, "123496");
}
