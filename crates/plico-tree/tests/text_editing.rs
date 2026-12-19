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
    let id = snapshot
        .node_by_role(SemanticRole::TextInput, "Message", None)
        .unwrap()
        .id;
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

    tester.source.dispatch(
        &mut tester.text,
        UiEvent::Ime(ImeEvent::Preedit {
            text: "かな".into(),
            cursor: Some((0, 3)),
        }),
    );
    tester.frame();
    let ime = tester.source.ime_state().unwrap();
    assert_eq!(ime.marked_range_utf16, Some(1..3));
    assert!(tester.source.primary_selection().unwrap().1.is_empty());
    assert_eq!(tester.view().0, "a😀b");
    tester.source.dispatch(
        &mut tester.text,
        UiEvent::Ime(ImeEvent::Commit("漢".into())),
    );
    tester.frame();
    assert_eq!(tester.view().0, "a漢b");
    assert_eq!(tester.source.ime_state().unwrap().marked_range_utf16, None);
    assert!(!tester.source.handle_semantic_action(select));

    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::ReplaceText {
                target: id,
                range: plico::TextReplacement::All,
                text: "New message".into(),
            })
    );
    tester.frame();
    assert_eq!(tester.view().0, "New message");
}

#[test]
fn ime_can_delete_an_exact_range_away_from_the_selection() {
    let mut tester = TreeTester::new(Demo("ab😀c".into()));
    tester.focus_input("Message");
    let snapshot = tester.semantics();
    let id = snapshot
        .node_by_role(SemanticRole::TextInput, "Message", None)
        .unwrap()
        .id;
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::SetTextSelection {
                target: id,
                revision: snapshot.input_text[&id].revision,
                selection: [0, 1],
            })
    );
    tester.frame();
    tester.source.dispatch(
        &mut tester.text,
        UiEvent::Ime(ImeEvent::DeleteRange {
            offset: 1,
            length: 4,
        }),
    );
    tester.frame();
    assert_eq!(tester.view().0, "abc");
    assert_eq!(tester.semantics().input_text[&id].selection, [0, 1]);
    tester.source.dispatch(
        &mut tester.text,
        UiEvent::Ime(ImeEvent::DeleteRange {
            offset: -2,
            length: 1,
        }),
    );
    tester.frame();
    assert_eq!(tester.view().0, "abc");

    tester.source.dispatch(
        &mut tester.text,
        UiEvent::Ime(ImeEvent::CommitWithSelection {
            text: "漢".into(),
            selection: plico::ImeCommitSelection {
                anchor: 1,
                caret: 0,
            },
        }),
    );
    tester.frame();
    assert_eq!(tester.view().0, "漢bc");
    assert_eq!(tester.semantics().input_text[&id].selection, [2, 1]);
    tester.source.dispatch(
        &mut tester.text,
        UiEvent::Ime(ImeEvent::CommitWithSelection {
            text: String::new(),
            selection: plico::ImeCommitSelection {
                anchor: 1,
                caret: 1,
            },
        }),
    );
    tester.frame();
    assert_eq!(tester.view().0, "漢bc");
    assert_eq!(tester.source.ime_state().unwrap().selection_utf16, 2..2);
}

#[test]
fn idle_time_between_rename_presses_is_measured_without_intermediate_redraws() {
    use plico_renderer::{Point, PointerButton, PointerEvent, PointerPhase, TextContext};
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
        .node_by_role(SemanticRole::Label, "Notes.md", None)
        .unwrap()
        .bounds;
    let position = Point {
        x: f64::from((bounds[0] + bounds[2]) * 0.5),
        y: f64::from((bounds[1] + bounds[3]) * 0.5),
    };
    let click = |source: &mut TreeSource<Filename>| {
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            source.handle_event(UiEvent::Pointer(PointerEvent {
                phase,
                position,
                button: Some(PointerButton::Primary),
                buttons: u32::from(phase == PointerPhase::Down),
                modifiers: Default::default(),
                properties: Default::default(),
            }));
        }
    };
    click(&mut source);
    clock.advance(Duration::from_secs(1)).unwrap();
    click(&mut source);
    assert!(
        source
            .semantics()
            .node_by_role(SemanticRole::TextInput, "Edit text", None)
            .is_none()
    );
    clock.advance(Duration::from_millis(100)).unwrap();
    click(&mut source);
    assert!(
        source
            .semantics()
            .node_by_role(SemanticRole::TextInput, "Edit text", None)
            .is_some()
    );
}

#[test]
fn native_menu_uses_its_window_and_ignores_a_reply_for_an_old_document() {
    use plico_renderer::{
        EffectCompletion, Point, PointerButton, PointerEvent, PointerPhase, WindowMetrics,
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
    let [x0, y0, x1, y1] = tester
        .semantics()
        .node_by_role(SemanticRole::TextInput, "Message", None)
        .unwrap()
        .bounds;
    let position = Point {
        x: f64::from((x0 + x1) / 2.),
        y: f64::from((y0 + y1) / 2.),
    };
    let response = tester.source.handle_event(UiEvent::Pointer(PointerEvent {
        position,
        phase: PointerPhase::Down,
        button: Some(PointerButton::Secondary),
        buttons: 2,
        modifiers: Default::default(),
        properties: Default::default(),
    }));
    assert!(response.handled);
    let request = tester.source.take_effect().unwrap();
    assert_eq!(request.scope, EffectScope::Window(window));
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected a native text menu");
    };
    assert_eq!(menu.window_id, window);
    assert!(menu.keyboard_focus.is_none());
    tester.source.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("paste".into())),
    });
    let read = tester.source.take_effect().unwrap();
    assert!(matches!(read.payload, EffectPayload::ClipboardRead));
    tester.type_text("x");
    let edited = tester.view().0.clone();
    assert_ne!(edited, "original");
    tester.source.complete_effect(EffectCompletion {
        id: read.id,
        op: read.payload.op(),
        result: EffectResult::ClipboardText(Some("late paste".into())),
    });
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

    let mut tester = TreeTester::new(Password {
        buffer: plico::TextBuffer::secret(),
        reveal: false,
    });
    tester.focus_input("Password");
    tester.source.dispatch(
        &mut tester.text,
        UiEvent::Ime(ImeEvent::Commit("鍵😀".into())),
    );
    tester.frame();
    assert!(tester.view().buffer.with_value(|value| value == "鍵😀"));
    for reveal in [false, true] {
        tester.source.update(|view| {
            view.reveal = reveal;
            view.buffer.edit(plico::InputEdit::SelectAll);
        });
        tester.frame();
        assert!(tester.source.selected_text().is_none());
        assert!(tester.source.primary_selection().unwrap().1.is_empty());
        let ime = tester.source.ime_state().unwrap();
        assert_eq!(ime.purpose, plico_renderer::WidgetImePurpose::Password);
        assert!(ime.surrounding_text.is_empty());
        let password = tester.find("Password").unwrap();
        assert_eq!(password.value, None);
        assert!(!tester.semantics().input_text.contains_key(&password.id));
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
    tester.source.dispatch(
        &mut tester.text,
        UiEvent::Ime(ImeEvent::Commit("你".into())),
    );
    tester.frame();
    assert_eq!(tester.source.ime_query_text(0..4).unwrap().value, "a你b");
}
