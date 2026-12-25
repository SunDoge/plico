use plico_renderer::{FrameSource, ImeEvent, SemanticAction, SemanticRole, UiEvent};
use plico_tree::{TreeTester, prelude::*};

struct Demo(String);

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            text_input("Message", &mut self.0).show(ui);
        });
    }
}

#[test]
fn semantic_selection_and_ime_commit_share_the_retained_document() {
    let mut tester = TreeTester::new(Demo("a😀b".into()));
    tester.focus_input("Message");
    let snapshot = tester.semantics();
    let id = snapshot.expect_node(SemanticRole::TextInput, "Message").id;
    let revision = snapshot.input_text[&id].revision;
    let select = SemanticAction::SetTextSelection {
        target: id,
        revision,
        selection: [1, 2],
    };
    assert!(tester.source.handle_semantic_action(select.clone()));
    tester.frame();
    assert_eq!(tester.semantics().input_text[&id].selection, [1, 2]);
    let ime = tester.source.ime_state().unwrap();
    assert_eq!(ime.selection_utf16, 1..3);
    assert_eq!(tester.source.primary_selection().unwrap().1, "😀");
    assert_eq!(tester.source.selected_text().as_deref(), Some("😀"));
    assert!(ime.cursor_area[3] > ime.cursor_area[1]);

    tester.dispatch_event(UiEvent::ime_preedit("かな", Some((0, 3))));
    let ime = tester.source.ime_state().unwrap();
    assert_eq!(ime.marked_range_utf16, Some(1..3));
    assert!(tester.source.primary_selection().unwrap().1.is_empty());
    assert_eq!(tester.view().0, "a😀b");
    tester.dispatch_event(UiEvent::ime_commit("漢"));
    assert_eq!(tester.view().0, "a漢b");
    assert_eq!(tester.source.ime_state().unwrap().marked_range_utf16, None);
    assert!(!tester.source.handle_semantic_action(select));

    tester.perform_action(SemanticAction::ReplaceText {
        target: id,
        range: plico::TextReplacement::All,
        text: "New message".into(),
    });
    assert_eq!(tester.view().0, "New message");
}

#[test]
fn ime_can_delete_an_exact_range_away_from_the_selection() {
    let mut tester = TreeTester::new(Demo("ab😀c".into()));
    tester.focus_input("Message");
    let snapshot = tester.semantics();
    let id = snapshot.expect_node(SemanticRole::TextInput, "Message").id;
    tester.perform_action(SemanticAction::SetTextSelection {
        target: id,
        revision: snapshot.input_text[&id].revision,
        selection: [0, 1],
    });
    tester.dispatch_event(UiEvent::Ime(ImeEvent::DeleteRange {
        offset: 1,
        length: 4,
    }));
    assert_eq!(tester.view().0, "abc");
    assert_eq!(tester.semantics().input_text[&id].selection, [0, 1]);
    tester.dispatch_event(UiEvent::Ime(ImeEvent::DeleteRange {
        offset: -2,
        length: 1,
    }));
    assert_eq!(tester.view().0, "abc");

    tester.dispatch_event(UiEvent::Ime(ImeEvent::CommitWithSelection {
        text: "漢".into(),
        selection: plico::ImeCommitSelection {
            anchor: 1,
            caret: 0,
        },
    }));
    assert_eq!(tester.view().0, "漢bc");
    assert_eq!(tester.semantics().input_text[&id].selection, [2, 1]);
    tester.dispatch_event(UiEvent::Ime(ImeEvent::CommitWithSelection {
        text: String::new(),
        selection: plico::ImeCommitSelection {
            anchor: 1,
            caret: 1,
        },
    }));
    assert_eq!(tester.view().0, "漢bc");
    assert_eq!(tester.source.ime_state().unwrap().selection_utf16, 2..2);
}

#[test]
fn idle_time_between_rename_presses_is_measured_without_intermediate_redraws() {
    use plico_renderer::{Point, TextContext};
    use plico_tree::TreeSource;
    use std::time::Duration;

    struct Filename(String);
    impl TreeView for Filename {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                editable_text(&mut self.0).show(ui);
            });
        }
    }

    let clock = plico::VirtualClock::default();
    let mut source = TreeSource::with_clock(Filename("Notes.md".into()), clock.clone());
    source.set_semantics_enabled(true);
    let mut text = TextContext::new();
    source.prepare_layout(&mut text, 480, 300).unwrap();
    let bounds = source
        .semantics()
        .expect_node(SemanticRole::Label, "Notes.md")
        .bounds;
    let position = Point::center_of(bounds);
    let click = |source: &mut TreeSource<Filename>| {
        for event in UiEvent::click(position) {
            source.handle_event(event);
        }
    };
    click(&mut source);
    clock.advance(Duration::from_secs(1)).unwrap();
    click(&mut source);
    source
        .semantics()
        .expect_absent(SemanticRole::TextInput, "Edit text");
    clock.advance(Duration::from_millis(100)).unwrap();
    click(&mut source);
    source
        .semantics()
        .expect_node(SemanticRole::TextInput, "Edit text");
}

#[test]
fn native_menu_uses_its_window_and_ignores_a_reply_for_an_old_document() {
    use plico_renderer::{
        Point, PointerButton, PointerPhase, WindowMetrics,
        platform::{EffectPayload, EffectResult, EffectScope, initial_window_resource_key},
    };

    let mut tester = TreeTester::new(Demo("original".into()));
    let window = initial_window_resource_key(4);
    tester
        .source
        .handle_event(UiEvent::WindowMetrics(WindowMetrics {
            window_key: window,
            ..Default::default()
        }));
    let position = Point::center_of(tester.node_bounds(SemanticRole::TextInput, "Message"));
    let response = tester.source.handle_event(UiEvent::mouse(
        PointerPhase::Down,
        position,
        Some(PointerButton::Secondary),
        2,
        Default::default(),
    ));
    assert!(response.handled);
    let request = tester.source.take_effect().unwrap();
    assert_eq!(request.scope, EffectScope::Window(window));
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected a native text menu");
    };
    assert_eq!(menu.window_id, window);
    assert!(menu.keyboard_focus.is_none());
    tester
        .source
        .complete_effect(request.reply(EffectResult::ContextMenuSelection(Some("paste".into()))));
    let read = tester.source.take_effect().unwrap();
    assert!(matches!(read.payload, EffectPayload::ClipboardRead));
    tester.type_text("x");
    let edited = tester.view().0.clone();
    assert_ne!(edited, "original");
    tester
        .source
        .complete_effect(read.reply(EffectResult::ClipboardText(Some("late paste".into()))));
    tester.frame();
    assert_eq!(tester.view().0, edited);
}

#[test]
fn password_reveal_keeps_platform_text_and_clipboard_protected() {
    struct Password {
        buffer: plico::TextBuffer,
        reveal: bool,
    }

    impl TreeView for Password {
        fn show(&mut self, ui: &mut Ui<'_>) {
            password_input("Password", &self.buffer)
                .password_visible(self.reveal)
                .show(ui);
        }
    }

    for reveal in [false, true] {
        let mut tester = TreeTester::new(Password {
            buffer: plico::TextBuffer::secret(),
            reveal,
        });
        tester.focus_input("Password");
        tester.dispatch_event(UiEvent::ime_commit("鍵😀-ab 12"));
        assert!(
            tester
                .view()
                .buffer
                .with_value(|value| value == "鍵😀-ab 12")
        );
        tester.advance(std::time::Duration::from_secs(1));
        tester.focus_input("Password");
        tester.advance(std::time::Duration::from_millis(80));
        tester.focus_input("Password");
        assert!(tester.source.selected_text().is_none());
        assert!(tester.source.primary_selection().unwrap().1.is_empty());
        let ime = tester.source.ime_state().unwrap();
        assert_eq!(ime.purpose, plico_renderer::WidgetImePurpose::Password);
        assert!(ime.surrounding_text.is_empty());
        let password = tester.find("Password").unwrap();
        assert_eq!(password.value, None);
        assert!(!tester.semantics().input_text.contains_key(&password.id));

        // Secret buffers intentionally hide selection offsets. Verify by replacing it.
        tester.dispatch_event(UiEvent::ime_commit("new"));
        assert!(tester.view().buffer.with_value(|value| value == "new"));
    }
}

#[test]
fn ime_replacement_and_queries_use_document_utf16_offsets() {
    let mut tester = TreeTester::new(Demo("a😀b".into()));
    tester.focus_input("Message");
    tester.frame();
    let bounds = tester.source.ime_query_bounds(1..3).unwrap();
    assert_eq!(bounds.actual_range, Some(1..3));
    let [x, y, right, bottom] = bounds.value;
    assert!(right > x && bottom > y);
    assert_eq!(
        tester
            .source
            .ime_character_index_for_point(plico_renderer::Point {
                x,
                y: (y + bottom) / 2.
            }),
        Some(1)
    );
    for edit in [
        ImeEvent::SelectRange(1..3),
        ImeEvent::Preedit {
            text: "ni".into(),
            cursor: Some((2, 2)),
        },
    ] {
        tester.source.dispatch(&mut tester.text, UiEvent::Ime(edit));
    }
    tester.frame();
    assert_eq!(tester.source.ime_query_text(0..4).unwrap().value, "anib");
    assert_eq!(
        tester.source.ime_state().unwrap().marked_range_utf16,
        Some(1..3)
    );
    tester.dispatch_event(UiEvent::ime_commit("你"));
    assert_eq!(tester.source.ime_query_text(0..4).unwrap().value, "a你b");
}

#[test]
fn disabling_ime_cancels_composition_without_disabling_text_or_paste() {
    struct Field {
        ime: bool,
        text: String,
    }

    impl TreeView for Field {
        fn show(&mut self, ui: &mut Ui<'_>) {
            text_input("Message", &mut self.text)
                .ime_enabled(self.ime)
                .show(ui);
        }
    }

    let mut tester = TreeTester::new(Field {
        ime: true,
        text: "A".into(),
    });
    tester.focus_input("Message");
    tester.dispatch_event(UiEvent::ime_preedit("zhong", None));
    let ime = tester.source.ime_state().unwrap();
    assert!(ime.marked_range_utf16.is_some());
    tester.source.update(|view| view.ime = false);
    tester.frame();
    assert!(tester.source.ime_state().is_none());
    assert!(tester.source.ime_query_text(0..1).is_none());
    assert!(tester.source.ime_query_bounds(0..1).is_none());
    assert!(
        tester
            .source
            .ime_character_index_for_point(plico_renderer::Point { x: 1., y: 1. })
            .is_none()
    );
    tester.dispatch_event(UiEvent::ime_preedit("late", None));
    tester.dispatch_event(UiEvent::ime_commit("中"));
    assert_eq!(tester.view().text, "A");
    tester.press_key("End");
    tester.dispatch_event(UiEvent::TextInput("B".into()));
    tester.dispatch_event(UiEvent::Paste("全".into()));
    assert_eq!(tester.view().text, "AB全");
    tester.source.update(|view| view.ime = true);
    tester.frame();
    let restored = tester.source.ime_state().unwrap();
    assert_eq!(restored.client_id, ime.client_id);
    assert!(restored.marked_range_utf16.is_none());
    tester.dispatch_event(UiEvent::ime_commit("中"));
    assert_eq!(tester.view().text, "AB全中");
}

#[test]
fn find_commands_route_from_another_field_but_never_interrupt_composition() {
    use plico::Modifiers;
    #[derive(Default)]
    struct Search {
        message: String,
        query: String,
        actions: Vec<FindAction>,
    }
    impl TreeView for Search {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().width_full().show(ui, |ui| {
                text_input("Message", &mut self.message).show(ui);
                if let Some(action) = find_bar(&mut self.query, 0, 2).show(ui) {
                    self.actions.push(action);
                }
            });
        }
    }
    let mut tester = TreeTester::new(Search::default());
    tester.focus_input("Message");
    let (key, mods) = if cfg!(target_os = "macos") {
        ("g", Modifiers::META)
    } else {
        ("F3", Modifiers::empty())
    };
    tester.dispatch_event(UiEvent::key_down(key, mods));
    tester.dispatch_event(UiEvent::key_down(key, mods | Modifiers::SHIFT));
    assert_eq!(
        tester.view().actions,
        [FindAction::Next, FindAction::Previous]
    );
    tester.dispatch_event(UiEvent::ime_preedit("かな", None));
    tester.dispatch_event(UiEvent::key_down(key, mods));
    assert_eq!(tester.view().actions.len(), 2);
}
