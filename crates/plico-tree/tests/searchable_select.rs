use plico_renderer::{
    FrameSource, ImeEvent, KeyEvent, KeyPhase, Modifiers, SemanticAction, SemanticRole, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Search {
    query: String,
    value: usize,
    changes: usize,
}

impl TreeView for Search {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let options = [
            SelectOption::new(0, 0, "Other"),
            SelectOption::new(1, 1, "中 Disabled").disabled(true),
            SelectOption::new(2, 2, "中 First"),
            SelectOption::new(3, 3, "中 Last"),
            SelectOption::new(4, 4, "Contains Alpha"),
            SelectOption::new(5, 5, "Alpha prefix"),
        ];
        column()
            .size_full()
            .padding(8.)
            .align(Align::Start)
            .show(ui, |ui| {
                let changed = select("Language", &mut self.value, &options)
                    .searchable(&mut self.query)
                    .width(200.)
                    .motion(plico::Motion::None)
                    .show(ui);
                self.changes += usize::from(changed);
                button("Next control").absolute(275., 0.).show(ui);
            });
    }
}

fn open() -> (TreeTester<Search>, u64, u64) {
    let mut ui = TreeTester::with_viewport(Search::default(), Size::new(440., 360.));
    let trigger = ui.find("Language").unwrap().id;
    ui.click("Language");
    let editor = ui
        .semantics()
        .node_by_role(SemanticRole::TextInput, "Search options", None)
        .unwrap()
        .id;
    assert_eq!(ui.semantics().focus, Some(editor));
    (ui, trigger, editor)
}

fn dispatch(ui: &mut TreeTester<Search>, event: UiEvent) -> plico_renderer::EventResponse {
    let response = ui.source.dispatch(&mut ui.text, event);
    ui.frame();
    response
}

#[test]
fn searchable_list_accepts_filtered_choices_from_the_keyboard_after_ime_commit() {
    for (navigation, chosen) in [(None, 2), (Some("ArrowDown"), 2), (Some("ArrowUp"), 3)] {
        let (mut ui, trigger, editor) = open();
        dispatch(
            &mut ui,
            UiEvent::Ime(ImeEvent::Preedit {
                text: "zhong".into(),
                cursor: None,
            }),
        );
        for composing_key in ["ArrowDown", "Enter"] {
            ui.press_key(composing_key);
            assert_eq!(ui.semantics().focus, Some(editor));
            assert!(ui.source.ime_state().unwrap().marked_range_utf16.is_some());
            assert_eq!(ui.view().query, "");
            assert_eq!(ui.view().value, 0);
        }
        dispatch(&mut ui, UiEvent::Ime(ImeEvent::Commit("中".into())));
        assert_eq!(ui.view().query, "中");
        assert!(ui.source.ime_state().unwrap().marked_range_utf16.is_none());
        let snapshot = ui.semantics();
        assert!(
            snapshot
                .node_by_role(SemanticRole::Option, "Other", None)
                .is_none()
        );
        let disabled = snapshot
            .node_by_role(SemanticRole::Option, "中 Disabled", None)
            .unwrap();
        assert!(disabled.disabled);
        if let Some(key) = navigation {
            let response = dispatch(
                &mut ui,
                UiEvent::Key(KeyEvent::logical(KeyPhase::Down, key, Modifiers::empty())),
            );
            assert!(response.handled && response.consume_key_text);
            assert_eq!(response.text_input, Some(true));
        }
        ui.press_key("Enter");
        assert_eq!(ui.view().value, chosen);
        assert_eq!(ui.view().changes, 1);
        assert_eq!(ui.semantics().focus, Some(trigger));
        assert!(
            ui.semantics()
                .node_by_role(SemanticRole::ListBox, "Language", None)
                .is_none()
        );
    }
}

#[test]
fn prefix_matches_win_and_accessible_option_focus_keeps_the_editor_active() {
    let (mut ui, trigger, editor) = open();
    ui.type_text("alpha");
    let snapshot = ui.semantics();
    let prefix = snapshot
        .node_by_role(SemanticRole::Option, "Alpha prefix", None)
        .unwrap();
    let contains = snapshot
        .node_by_role(SemanticRole::Option, "Contains Alpha", None)
        .unwrap();
    assert!(prefix.bounds[1] < contains.bounds[1]);
    assert!(ui.source.handle_semantic_action(SemanticAction::Focus {
        target: contains.id
    }));
    ui.frame();
    assert_eq!(ui.semantics().focus, Some(editor));
    assert_eq!(
        ui.semantics()
            .node_by_role(SemanticRole::ComboBox, "Language", None)
            .unwrap()
            .active_descendant,
        Some(contains.id)
    );
    ui.press_key("Escape");
    assert_eq!(ui.semantics().focus, Some(trigger));
    assert_eq!(ui.view().value, 0);
    assert_eq!(ui.view().query, "alpha");
}

#[test]
fn empty_match_does_not_commit_and_clicking_outside_does_not_steal_focus() {
    let (mut ui, _, _) = open();
    ui.type_text("missing");
    assert!(ui.has_text("No matching options"));
    ui.press_key("Enter");
    assert_eq!(ui.view().value, 0);
    assert_eq!(ui.view().changes, 0);
    assert!(ui.find("Search options").is_some());
    let next = ui.find("Next control").unwrap();
    let [x0, y0, x1, y1] = next.bounds;
    ui.click_point((x0 + x1) * 0.5, (y0 + y1) * 0.5);
    assert_eq!(ui.semantics().focus, Some(next.id));
    assert!(ui.find("Search options").is_none());
}

#[test]
fn tab_moves_focus_out_and_closes_the_search() {
    let (mut ui, _, editor) = open();
    ui.press_key("Tab");
    assert!(ui.find("Search options").is_none());
    assert_ne!(ui.semantics().focus, Some(editor));
    assert_eq!(ui.view().changes, 0);
}

#[test]
fn escape_cancels_preedit_before_closing_the_popup() {
    let (mut ui, trigger, editor) = open();
    dispatch(
        &mut ui,
        UiEvent::Ime(ImeEvent::Preedit {
            text: "zhong".into(),
            cursor: None,
        }),
    );
    ui.press_key("Escape");
    assert_eq!(ui.semantics().focus, Some(editor));
    assert!(ui.source.ime_state().unwrap().marked_range_utf16.is_none());
    assert_eq!(ui.view().query, "");
    ui.press_key("Escape");
    assert_eq!(ui.semantics().focus, Some(trigger));
    assert!(ui.find("Search options").is_none());
}
