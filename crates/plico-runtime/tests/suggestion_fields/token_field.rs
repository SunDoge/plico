use plico::prelude::*;
use plico_renderer::SemanticRole;
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct Tokens {
    tokens: Vec<String>,
    query: String,
    bind: bool,
    changes: usize,
    queries: usize,
}

impl HostView for Tokens {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).children(|cx| {
            let options = if self.bind {
                &["Émile", "Amélie"][..]
            } else {
                &["Print", "Proof"][..]
            };
            let field = token_field(cx, "Recipients", &mut self.tokens, options)
                .width(238.)
                .placeholder("Add recipient");
            let response = if self.bind {
                field.query(&mut self.query).response()
            } else {
                field.response()
            };
            self.changes += usize::from(response.tokens_changed());
            self.queries += usize::from(response.query_changed());
        });
    }
}

#[test]
fn token_field_adds_unique_values_removes_and_keeps_the_editor_focused() {
    let mut ui = Tester::new(Tokens::default(), 500, 450).unwrap();
    ui.key("Tab").unwrap();
    ui.type_text(" Print, Print, Proof,  ").unwrap();
    assert_eq!(ui.view().tokens, ["Print", "Proof"]);
    assert_eq!(ui.view().changes, 1);
    ui.type_text("Pri").unwrap();
    assert!(ui.all_by_role(SemanticRole::Option).is_empty());
    for _ in 0..3 {
        ui.key("Backspace").unwrap();
    }
    // The earlier paste left two spaces in the editor after its final comma.
    for _ in 0..2 {
        ui.key("Backspace").unwrap();
    }
    assert_eq!(ui.view().tokens, ["Print", "Proof"]);
    ui.key("Backspace").unwrap();
    assert_eq!(ui.view().tokens, ["Print"]);
    let editor = ui
        .get_by_role(SemanticRole::ComboBox, "Recipients")
        .unwrap();
    ui.move_to("Remove Print").unwrap();
    ui.click("Remove Print").unwrap();
    assert!(ui.view().tokens.is_empty());
    assert_eq!(ui.snapshot().focus, Some(editor.id));

    ui.type_text("Pro").unwrap();
    ui.key("ArrowDown").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().tokens, ["Proof"]);
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    ui.type_text("Free-form").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().tokens, ["Proof", "Free-form"]);
}

#[test]
fn bound_query_preserves_application_order_and_the_popup_spans_the_wrapping_field() {
    let mut ui = Tester::new(
        Tokens {
            tokens: vec![
                "A long recipient name".into(),
                "Another recipient name".into(),
            ],
            bind: true,
            ..Tokens::default()
        },
        500,
        510,
    )
    .unwrap();
    let first = ui
        .get_by_role(SemanticRole::Button, "Remove A long recipient name")
        .unwrap();
    let second = ui
        .get_by_role(SemanticRole::Button, "Remove Another recipient name")
        .unwrap();
    assert!(second.bounds[1] > first.bounds[1], "chips should wrap");
    ui.key("Tab").unwrap();
    ui.type_text("emile").unwrap();
    assert_eq!(ui.view().query, "emile");
    assert_eq!(ui.view().queries, 1);
    let tree = ui.snapshot();
    let editor = ui
        .get_by_role(SemanticRole::ComboBox, "Recipients")
        .unwrap();
    let group = ui.get_by_role(SemanticRole::Group, "Recipients").unwrap();
    assert_eq!(group.bounds[2] - group.bounds[0], 238.);
    let options = ui.all_by_role(SemanticRole::Option);
    assert_eq!(
        options
            .iter()
            .map(|node| node.label.as_deref().unwrap())
            .collect::<Vec<_>>(),
        ["Émile", "Amélie"]
    );
    let popup = tree
        .nodes
        .iter()
        .find(|node| node.role == SemanticRole::ListBox)
        .unwrap();
    assert_eq!(editor.controls, vec![popup.id]);
    assert!(
        ((group.bounds[2] - group.bounds[0]) - (popup.bounds[2] - popup.bounds[0])).abs() <= 1.
    );
    ui.click("Émile").unwrap();
    assert_eq!(ui.view().tokens.last().map(String::as_str), Some("Émile"));
    assert_eq!(ui.view().query, "");
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    let reported = ui.view().queries;
    ui.update_view(|view| view.query = "remote".into()).unwrap();
    assert_eq!(ui.view().queries, reported);
    assert_eq!(
        ui.get_by_role(SemanticRole::ComboBox, "Recipients")
            .unwrap()
            .value
            .as_deref(),
        Some("remote")
    );
    let options = ui.all_by_role(SemanticRole::Option);
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].label.as_deref(), Some("Amélie"));
}

#[test]
fn token_field_padding_and_programmatic_focus_target_the_draft_editor() {
    #[derive(Default)]
    struct Draft {
        tags: Vec<String>,
        requested: bool,
    }
    impl HostView for Draft {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(240.).children(|cx| {
                token_field(cx, "Tags", &mut self.tags, &[])
                    .autofocus(true)
                    .request_focus(std::mem::take(&mut self.requested))
                    .response();
                button(cx).text("Outside");
            });
        }
    }
    let mut ui = Tester::new(Draft::default(), 440, 300).unwrap();
    let editor = ui.get_by_role(SemanticRole::TextInput, "Tags").unwrap();
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    ui.click("Outside").unwrap();
    let field = ui.get_by_role(SemanticRole::Group, "Tags").unwrap();
    let x = f64::from(field.bounds[0] + 2.);
    let y = f64::from((field.bounds[1] + field.bounds[3]) * 0.5);
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    ui.type_text("red,").unwrap();
    assert_eq!(ui.view().tags, ["red"]);
    ui.click("Outside").unwrap();
    ui.update_view(|app| app.requested = true).unwrap();
    assert_eq!(ui.snapshot().focus, Some(editor.id));
}

#[test]
fn a_shorter_suggestion_list_keeps_its_last_token_candidate_highlighted() {
    #[derive(Default)]
    struct AddressBook {
        tags: Vec<String>,
        draft: String,
        short: bool,
    }

    impl HostView for AddressBook {
        fn show(&mut self, cx: &mut UiContext) {
            let results: &[&str] = if self.short {
                &["Ada"]
            } else {
                &["Ada", "Grace"]
            };
            token_field(cx, "To", &mut self.tags, results)
                .query(&mut self.draft)
                .autofocus(true)
                .response();
        }
    }

    let mut ui = Tester::new(AddressBook::default(), 400, 300).unwrap();
    ui.type_text("a").unwrap();
    ui.key("ArrowDown").unwrap();
    ui.key("ArrowDown").unwrap();
    assert_eq!(
        ui.get_by_role(SemanticRole::ComboBox, "To")
            .unwrap()
            .active_descendant,
        Some(ui.find("Grace").unwrap().id)
    );
    ui.update_view(|form| form.short = true).unwrap();
    assert_eq!(
        ui.get_by_role(SemanticRole::ComboBox, "To")
            .unwrap()
            .active_descendant,
        Some(ui.find("Ada").unwrap().id)
    );
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().tags, ["Ada"]);
}

#[test]
fn bound_draft_tokenizes_external_replacements_and_only_committed_ime_text() {
    use plico_renderer::{ImeEvent, UiEvent};
    let mut ui = Tester::new(
        Tokens {
            bind: true,
            ..Default::default()
        },
        500,
        450,
    )
    .unwrap();
    ui.key("Tab").unwrap();
    let editor = ui
        .get_by_role(SemanticRole::ComboBox, "Recipients")
        .unwrap()
        .id;
    ui.update_view(|view| view.query = " Ada, Ada,Grace,Li".into())
        .unwrap();
    assert_eq!(ui.view().tokens, ["Ada", "Grace"]);
    assert_eq!(ui.view().query, "Li");
    assert_eq!((ui.view().changes, ui.view().queries), (1, 1));
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "娜,".into(),
        cursor: None,
    }))
    .unwrap();
    assert_eq!(ui.view().query, "Li");
    assert_eq!(ui.view().tokens, ["Ada", "Grace"]);
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Commit("娜,".into())))
        .unwrap();
    assert_eq!(ui.view().tokens, ["Ada", "Grace", "Li娜"]);
    assert!(ui.view().query.is_empty());
    assert_eq!((ui.view().changes, ui.view().queries), (2, 2));
    assert_eq!(ui.snapshot().focus, Some(editor));
}
