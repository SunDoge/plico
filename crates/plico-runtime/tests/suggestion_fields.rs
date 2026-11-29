use plico::prelude::*;
use plico_renderer::SemanticRole;
use plico_runtime::{HostView, testing::Tester};

struct Form {
    choice: String,
    query: String,
    submissions: usize,
    outside: usize,
}

impl HostView for Form {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        row(cx).gap(20).children(|cx| {
            column(cx).gap(10).children(|cx| {
                combobox(
                    cx,
                    "Font",
                    &mut self.choice,
                    &["Super Mono", "Inter", "Mono Sans", "Monospace"],
                );
                let response = autocomplete(
                    cx,
                    "City",
                    &mut self.query,
                    &["New York", "York", "Yorkshire", "Oslo"],
                );
                self.submissions += usize::from(response.submitted());
            });
            if button(cx).text("Outside").clicked() {
                self.outside += 1;
            }
        });
    }
}

fn form() -> Tester<Form> {
    Tester::new(
        Form {
            choice: "Inter".into(),
            query: String::new(),
            submissions: 0,
            outside: 0,
        },
        420,
        440,
    )
    .unwrap()
}

fn editor_has_focus(ui: &Tester<Form>, label: &str) -> bool {
    let editor = ui.get_by_role(SemanticRole::ComboBox, label).unwrap();
    ui.snapshot().focus == Some(editor.id)
}

#[test]
fn combobox_filters_selects_and_never_moves_focus_to_options() {
    let mut ui = form();
    assert_eq!(
        ui.get_by_role(SemanticRole::ComboBox, "Font")
            .unwrap()
            .value
            .as_deref(),
        Some("Inter")
    );
    ui.click("Font").unwrap();
    assert!(editor_has_focus(&ui, "Font"));
    assert_eq!(ui.all_by_role(SemanticRole::Option).len(), 4);
    ui.type_text("mono").unwrap();
    assert_eq!(ui.view().choice, "Inter");
    let options = ui.all_by_role(SemanticRole::Option);
    let labels: Vec<_> = options
        .iter()
        .map(|node| node.label.as_deref().unwrap())
        .collect();
    assert_eq!(labels, ["Mono Sans", "Monospace", "Super Mono"]);
    ui.key("ArrowDown").unwrap();
    let editor = ui.get_by_role(SemanticRole::ComboBox, "Font").unwrap();
    assert_eq!(editor.active_descendant, Some(options[1].id));
    assert!(editor_has_focus(&ui, "Font"));
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().choice, "Monospace");
    assert!(ui.all_by_role(SemanticRole::Option).is_empty());
    assert!(editor_has_focus(&ui, "Font"));

    ui.click("Show options").unwrap();
    assert!(editor_has_focus(&ui, "Font"));
    ui.move_to("Super Mono").unwrap();
    assert!(editor_has_focus(&ui, "Font"));
    ui.click("Super Mono").unwrap();
    assert_eq!(ui.view().choice, "Super Mono");
    assert!(editor_has_focus(&ui, "Font"));
}

#[test]
fn autocomplete_keeps_free_text_and_outside_clicks_work_while_open() {
    let mut ui = form();
    ui.click("City").unwrap();
    ui.type_text("York").unwrap();
    assert_eq!(ui.view().query, "York");
    let options = ui.all_by_role(SemanticRole::Option);
    let labels: Vec<_> = options
        .iter()
        .map(|node| node.label.as_deref().unwrap())
        .collect();
    assert_eq!(labels, ["Yorkshire", "New York"]);
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().submissions, 1);
    assert_eq!(ui.view().query, "York");

    ui.key("ArrowDown").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().query, "Yorkshire");
    assert_eq!(ui.view().submissions, 1);
    assert!(editor_has_focus(&ui, "City"));

    ui.click("Font").unwrap();
    ui.type_text("Sans").unwrap();
    assert!(!ui.all_by_role(SemanticRole::Option).is_empty());
    ui.key("Escape").unwrap();
    assert!(ui.all_by_role(SemanticRole::Option).is_empty());
    ui.key("ArrowDown").unwrap();
    ui.click("Outside").unwrap();
    assert_eq!(ui.view().outside, 1);
    assert_eq!(ui.view().choice, "Inter");
    assert_eq!(
        ui.get_by_role(SemanticRole::ComboBox, "Font")
            .unwrap()
            .value
            .as_deref(),
        Some("Inter")
    );
    assert!(ui.all_by_role(SemanticRole::Option).is_empty());
}

#[test]
fn suggestion_lists_reveal_keyboard_selection_and_respect_the_parent_dialog() {
    struct Dialog {
        dialog: ModalState,
        choice: String,
    }

    impl HostView for Dialog {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            modal(cx, &mut self.dialog)
                .title("Settings")
                .motion(Motion::None)
                .children(|cx| {
                    combobox(
                        cx,
                        "Font",
                        &mut self.choice,
                        &[
                            "Alpha",
                            "Beta",
                            "Gamma",
                            "Delta",
                            "Basic Sans",
                            "Else",
                            "Futura",
                            "Geist",
                            "Helvetica",
                            "Inter",
                            "JetBrains Mono",
                            "Karmina",
                            "Lato",
                            "Manrope",
                            "Noto",
                            "Optima",
                            "Palatino",
                            "Quicksand",
                            "Roboto",
                            "Sora",
                            "Zilla Slab",
                        ],
                    );
                });
        }
    }

    let mut dialog = ModalState::default();
    dialog.open();
    let mut ui = Tester::new(
        Dialog {
            dialog,
            choice: "Inter".into(),
        },
        620,
        420,
    )
    .unwrap();
    // The modal autofocuses its first editable control. Up opens the list at
    // the last option, which does not fit in the initial viewport.
    ui.key("ArrowUp").unwrap();
    let editor = ui.get_by_role(SemanticRole::ComboBox, "Font").unwrap();
    let last = ui.get_by_role(SemanticRole::Option, "Zilla Slab").unwrap();
    let tree = ui.snapshot();
    let popup = tree
        .nodes
        .iter()
        .find(|node| node.role == SemanticRole::ListBox)
        .unwrap();
    assert_eq!(tree.focus, Some(editor.id));
    assert_eq!(editor.active_descendant, Some(last.id));
    assert!(
        last.bounds[1] < popup.bounds[3] && last.bounds[3] > popup.bounds[1],
        "the last row {:?} should be inside {:?}",
        last.bounds,
        popup.bounds
    );
    ui.click("Zilla Slab").unwrap();
    assert_eq!(ui.view().choice, "Zilla Slab");
    assert!(ui.view().dialog.is_open());
    ui.key("ArrowDown").unwrap();
    ui.key("Escape").unwrap();
    assert!(ui.all_by_role(SemanticRole::Option).is_empty());
    assert!(ui.view().dialog.is_open());
    ui.type_text("no such font").unwrap();
    assert!(ui.all_by_role(SemanticRole::ListBox).is_empty());
    ui.key("Escape").unwrap();
    assert!(
        ui.view().dialog.is_open(),
        "Escape first clears the unmatched query's popup state"
    );
    ui.key("Escape").unwrap();
    assert!(!ui.view().dialog.is_open());
}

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
        column(cx).width(238.).children(|cx| {
            let options = if self.bind {
                &["Émile", "Amélie"][..]
            } else {
                &["Print", "Proof"][..]
            };
            let field = token_field(cx, "Recipients", &mut self.tokens, options)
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

#[derive(Default)]
struct CustomSuggestions {
    query: String,
    open: bool,
    choice: String,
    submitted: usize,
}
impl HostView for CustomSuggestions {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).width(230.).children(|cx| {
            let result = combobox_base(cx, "Recipient", &mut self.query)
                .open(&mut self.open)
                .empty_message("No recipients")
                .panel_style(plico::Style {
                    padding: 4.,
                    scroll_y: true,
                    ..Default::default()
                })
                .show(
                    |input| input.width(200.).padding(4.).response(),
                    |query, filtering| {
                        ["Ada", "Alan", "Grace"]
                            .into_iter()
                            .filter(|s| !filtering || s.starts_with(query))
                            .collect()
                    },
                    |item, label, on| {
                        item.height(32.)
                            .children(|cx| {
                                text!(cx, "{label} {}", if on { "selected" } else { "" });
                            })
                            .response
                    },
                );
            if let Some(choice) = result.chosen {
                self.choice = choice.to_owned();
            }
            self.submitted += usize::from(result.submitted);
            button(cx).text("Elsewhere");
        });
    }
}

#[test]
fn custom_combobox_preserves_the_query_and_announces_an_empty_list_once() {
    let mut ui = Tester::new(CustomSuggestions::default(), 400, 320).unwrap();
    ui.set_accessibility_enabled(true);
    ui.update_view(|app| app.open = true).unwrap();
    let editor = ui.get_by_role(SemanticRole::ComboBox, "Recipient").unwrap();
    let panel = ui.all_by_role(SemanticRole::ListBox);
    assert_eq!(panel.len(), 1);
    assert_eq!(editor.controls, [panel[0].id]);
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    assert!(panel[0].bounds[2] - panel[0].bounds[0] >= 200.);
    ui.key("ArrowUp").unwrap();
    let first = ui.get_by_role(SemanticRole::Option, "Ada").unwrap();
    assert_eq!(first.states.set_position, Some(1));
    assert_eq!(first.states.set_size, Some(3));
    assert_eq!(
        ui.find("Recipient").unwrap().active_descendant,
        Some(first.id)
    );
    ui.key("Escape").unwrap();
    assert!(!ui.view().open);
    ui.key("ArrowUp").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().choice, "Grace");
    assert!(ui.view().query.is_empty());
    ui.type_text("Z").unwrap();
    assert!(ui.find("No recipients").is_ok());
    assert_eq!(ui.take_accessibility_announcements(), ["No recipients"]);
    ui.type_text("z").unwrap();
    assert!(ui.take_accessibility_announcements().is_empty());
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().submitted, 1);
    ui.click("Elsewhere").unwrap();
    assert!(!ui.view().open);
    assert!(ui.all_by_role(SemanticRole::ListBox).is_empty());
}

#[test]
fn rtl_combobox_opener_uses_the_trailing_edge() {
    struct Rtl(String);
    impl HostView for Rtl {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).direction(Direction::Rtl).children(|cx| {
                combobox(cx, "Language", &mut self.0, &["Arabic", "Hebrew"]);
            });
        }
    }
    let mut ui = Tester::new(Rtl("Arabic".into()), 400, 320).unwrap();
    let editor = ui.find("Language").unwrap();
    let opener = ui.find("Show options").unwrap();
    assert!((opener.bounds[0] - editor.bounds[0]).abs() <= 2.);
    ui.click("Show options").unwrap();
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    ui.click("Hebrew").unwrap();
    assert_eq!(ui.view().0, "Hebrew");
}
