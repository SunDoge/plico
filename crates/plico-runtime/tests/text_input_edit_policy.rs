use std::{cell::RefCell, rc::Rc};

use plico::prelude::*;
use plico_renderer::{
    ClipboardRequest, EffectCompletion, FrameSource, ImeEvent, KeyEvent, KeyPhase, SemanticAction,
    SemanticRole, TextContext, UiEvent,
    platform::{EffectPayload, EffectResult},
};
use plico_runtime::{HostView, Source, testing::Tester};

#[derive(Default)]
struct Editors {
    value: TextBuffer,
    draft: String,
    pastes: Rc<RefCell<Vec<String>>>,
    intercept: bool,
    locked: bool,
}

impl HostView for Editors {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).gap(12.).padding(8.).children(|cx| {
            let limited = text_input(cx, "Limited", &self.value)
                .max_length(4)
                .read_only(self.locked);
            if self.intercept {
                let pastes = self.pastes.clone();
                limited
                    .on_paste(move |text| {
                        pastes.borrow_mut().push(text.to_owned());
                        text.starts_with("block")
                    })
                    .response();
            } else {
                limited.response();
            }
            text_input(cx, "Unlimited", &self.value);
            text_area_base(cx, "Draft", &mut self.draft).max_length(4);
        });
    }
}

fn tester(intercept: bool) -> Tester<Editors> {
    Tester::new(
        Editors {
            intercept,
            ..Editors::default()
        },
        500,
        300,
    )
    .unwrap()
}

fn shortcut(ui: &mut Tester<Editors>, key: &str, modifiers: Modifiers) -> Option<ClipboardRequest> {
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        key,
        primary | modifiers,
    )))
    .unwrap()
    .clipboard
}

fn value(ui: &Tester<Editors>) -> String {
    ui.view().value.text().unwrap()
}

#[test]
fn accessibility_replacements_obey_the_active_editor_limits_and_undo() {
    use plico::TextReplacement::{All, Selection};
    let buffer = TextBuffer::new();
    let mut ui = Source::new(Editors {
        value: buffer.clone(),
        intercept: true,
        ..Editors::default()
    });
    let mut text = TextContext::new();
    ui.prepare_layout(&mut text, (500, 300)).unwrap();
    let editor = ui
        .semantics()
        .node_by_role(SemanticRole::TextInput, "Limited", None)
        .unwrap()
        .clone();
    assert!(editor.states.text_editable);
    let replace = |range, text: &str| SemanticAction::ReplaceText {
        target: editor.id,
        range,
        text: text.into(),
    };
    assert!(ui.handle_semantic_action(replace(All, "a😀bc")));
    ui.prepare_layout(&mut text, (500, 300)).unwrap();
    assert_eq!(buffer.text().as_deref(), Some("a😀b"));
    assert_eq!(ui.semantics().focus, Some(editor.id));
    buffer.edit(plico::InputEdit::SelectRange(0, 1));
    assert!(ui.handle_semantic_action(replace(Selection, "你z")));
    assert_eq!(buffer.text().as_deref(), Some("你😀b"));
    assert!(ui.view().pastes.borrow().is_empty());
    buffer.edit(plico::InputEdit::Undo);
    assert_eq!(buffer.text().as_deref(), Some("a😀b"));
    assert!(ui.handle_semantic_action(replace(All, "")));
    assert_eq!(buffer.text().as_deref(), Some(""));

    ui.update(|view| view.locked = true);
    ui.prepare_layout(&mut text, (500, 300)).unwrap();
    assert!(
        !ui.semantics()
            .node_by_role(SemanticRole::TextInput, "Limited", None)
            .unwrap()
            .states
            .text_editable
    );
    assert!(!ui.handle_semantic_action(replace(All, "blocked")));
    assert_eq!(buffer.text().as_deref(), Some(""));
}

#[test]
fn text_ranges_keep_shared_editors_distinct_and_never_expose_passwords() {
    struct Fields {
        plain: TextBuffer,
        password: TextBuffer,
    }
    impl HostView for Fields {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            text_input(cx, "Read only", &self.plain).read_only(true);
            text_input(cx, "Editable", &self.plain);
            text_input(cx, "Password", &self.password).password_visible(true);
        }
    }
    let plain = TextBuffer::multiline();
    plain.set("a😀e\u{301}\nNext".to_owned().into());
    let password = TextBuffer::secret();
    password.set("hidden".to_owned().into());
    let mut ui = Source::new(Fields {
        plain: plain.clone(),
        password,
    });
    let mut context = TextContext::new();
    ui.prepare_layout(&mut context, (400, 260)).unwrap();
    let tree = ui.semantics();
    let field = |name| {
        tree.node_by_role(SemanticRole::TextInput, name, None)
            .unwrap()
            .id
    };
    let read_only = field("Read only");
    let editable = field("Editable");
    let password = field("Password");
    let doc = &tree.input_text[&read_only];
    assert_eq!(doc.runs[0].value, "a😀e\u{301}\n");
    assert_eq!(doc.runs[0].character_lengths, [1, 4, 3, 1]);
    assert_eq!(doc.runs[1].start, 5);
    assert_ne!(doc.revision, tree.input_text[&editable].revision);
    assert!(!tree.input_text.contains_key(&password));
    let select = |target| SemanticAction::SetTextSelection {
        target,
        revision: doc.revision,
        selection: [4, 1],
    };
    assert!(!ui.handle_semantic_action(select(editable)));
    assert!(!ui.handle_semantic_action(select(password)));
    assert!(ui.handle_semantic_action(select(read_only)));
    assert_eq!(plain.selection_bytes(), (1, "a😀e\u{301}".len()));
    assert_eq!(ui.semantics().input_text[&read_only].selection, [4, 1]);
    plain.set("Changed".to_owned().into());
    assert!(!ui.handle_semantic_action(select(read_only)));
}

#[test]
fn accessible_text_geometry_follows_soft_wrap_and_the_windowed_editor_scroll() {
    struct Document {
        value: String,
        scroll: ScrollState,
    }
    impl HostView for Document {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            text_area(cx, "Document", &mut self.value)
                .width(100.)
                .lines(3, 3)
                .track_scroll(&self.scroll);
        }
    }
    let mut value = "alpha beta gamma delta epsilon zeta eta theta\n".to_owned();
    for line in 0..75 {
        value.push_str(&format!("Row {line}\n"));
    }
    let scroll = ScrollState::default();
    let mut ui = Source::new(Document {
        value: value.clone(),
        scroll: scroll.clone(),
    });
    let mut context = TextContext::new();
    ui.prepare_layout(&mut context, (400, 260)).unwrap();
    let first = ui.semantics();
    let target = first
        .node_by_role(SemanticRole::TextInput, "Document", None)
        .unwrap()
        .id;
    let document = &first.input_text[&target];
    assert_eq!(
        document
            .runs
            .iter()
            .map(|run| run.value.as_str())
            .collect::<String>(),
        value
    );
    let first_lines = &document.visible[0].runs;
    assert!(first_lines[0].ends_line && !first_lines[0].value.ends_with('\n'));
    let top = first_lines[0].geometry.as_ref().unwrap().bounds;
    let next = first_lines[1].geometry.as_ref().unwrap().bounds;
    assert!(next[1] > top[1] && top[2] > top[0]);
    assert_eq!(
        first_lines[0].geometry.as_ref().unwrap().positions.len(),
        first_lines[0].character_lengths.len()
    );

    ui.update(|_| scroll.scroll_to(0., f32::MAX));
    ui.prepare_layout(&mut context, (400, 260)).unwrap();
    let after = ui.semantics();
    let scrolled = &after.input_text[&target];
    assert_eq!(scrolled.revision, document.revision);
    assert!(std::sync::Arc::ptr_eq(&scrolled.runs, &document.runs));
    assert!(scrolled.visible[0].replaces.start > 65);
    assert!(
        scrolled
            .visible
            .iter()
            .flat_map(|layout| layout.runs.iter())
            .any(|run| run.value.contains("Row 74") && run.geometry.is_some())
    );
}

#[test]
fn user_insertions_count_utf16_at_the_active_control_and_preserve_programmatic_text() {
    let mut ui = tester(false);
    ui.click("Limited").unwrap();
    ui.type_text("abc").unwrap();
    ui.type_text("🌱z").unwrap();
    assert_eq!(value(&ui), "abc");

    shortcut(&mut ui, "a", Modifiers::empty());
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "ab🌱z".into(),
        cursor: None,
    }))
    .unwrap();
    assert_eq!(value(&ui), "abc");
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Commit("ab🌱z".into())))
        .unwrap();
    assert_eq!(value(&ui), "ab🌱");

    ui.click("Draft").unwrap();
    ui.type_text("a").unwrap();
    ui.key("Enter").unwrap();
    ui.type_text("🌱z").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().draft, "a\n🌱");

    ui.click("Unlimited").unwrap();
    shortcut(&mut ui, "a", Modifiers::empty());
    ui.type_text("unlimited").unwrap();
    assert_eq!(value(&ui), "unlimited");
    ui.click("Limited").unwrap();
    shortcut(&mut ui, "a", Modifiers::empty());
    ui.type_text("12345").unwrap();
    assert_eq!(value(&ui), "1234");
    shortcut(&mut ui, "z", Modifiers::empty());
    assert_eq!(value(&ui), "unlimited");
    shortcut(&mut ui, "z", Modifiers::SHIFT);
    assert_eq!(value(&ui), "1234");
    ui.update_view(|view| view.value.set("set by the application".to_owned().into()))
        .unwrap();
    assert_eq!(value(&ui), "set by the application");
}

#[test]
fn clipboard_shortcut_calls_the_mounted_handler_before_truncation() {
    let mut ui = tester(true);
    ui.click("Limited").unwrap();
    ui.type_text("old").unwrap();
    shortcut(&mut ui, "a", Modifiers::empty());
    let selection = ui.view().value.selection_display_bytes();
    assert_eq!(
        shortcut(&mut ui, "v", Modifiers::empty()),
        Some(ClipboardRequest::ReadIncludingEmpty)
    );
    for paste in ["block this", ""] {
        ui.dispatch_event(UiEvent::Paste(paste.into())).unwrap();
        assert_eq!(value(&ui), "old");
        assert_eq!(ui.view().value.selection_display_bytes(), selection);
    }
    ui.dispatch_event(UiEvent::Paste("a🌱z!".into())).unwrap();
    assert_eq!(value(&ui), "a🌱z");
    assert_eq!(*ui.view().pastes.borrow(), ["block this", "", "a🌱z!"]);
    shortcut(&mut ui, "z", Modifiers::empty());
    assert_eq!(value(&ui), "old");
    shortcut(&mut ui, "z", Modifiers::empty());
    assert_eq!(value(&ui), "");

    ui.update_view(|view| view.intercept = false).unwrap();
    assert_eq!(
        shortcut(&mut ui, "v", Modifiers::empty()),
        Some(ClipboardRequest::Read)
    );
    ui.dispatch_event(UiEvent::Paste("block this".into()))
        .unwrap();
    assert_eq!(value(&ui), "bloc");
    assert_eq!(ui.view().pastes.borrow().len(), 3);
}

fn paste_from_context_menu(ui: &mut Tester<Editors>, text: Option<&str>) {
    ui.key("ContextMenu").unwrap();
    let menu = ui.take_effect().unwrap();
    assert!(matches!(menu.payload, EffectPayload::ContextMenuShow(_)));
    ui.complete_effect(EffectCompletion {
        id: menu.id,
        op: menu.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("paste".into())),
    })
    .unwrap();
    let clipboard = ui.take_effect().unwrap();
    assert_eq!(clipboard.payload, EffectPayload::ClipboardRead);
    ui.complete_effect(EffectCompletion {
        id: clipboard.id,
        op: clipboard.payload.op(),
        result: EffectResult::ClipboardText(text.map(str::to_owned)),
    })
    .unwrap();
}

#[test]
fn context_menu_paste_uses_the_same_length_and_interception_policy() {
    let mut ui = tester(true);
    ui.click("Limited").unwrap();
    ui.type_text("old").unwrap();
    shortcut(&mut ui, "a", Modifiers::empty());
    paste_from_context_menu(&mut ui, None);
    paste_from_context_menu(&mut ui, Some("block this"));
    assert_eq!(value(&ui), "old");
    paste_from_context_menu(&mut ui, Some("ab🌱z"));
    assert_eq!(value(&ui), "ab🌱");
    assert_eq!(*ui.view().pastes.borrow(), ["", "block this", "ab🌱z"]);
}

#[test]
fn marked_text_owns_word_keys_until_the_native_commit() {
    let mut ui = tester(false);
    ui.click("Unlimited").unwrap();
    ui.type_text("草稿 ").unwrap();
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "nihao".into(),
        cursor: Some((2, 5)),
    }))
    .unwrap();
    let word = if cfg!(target_os = "macos") {
        Modifiers::ALT
    } else {
        Modifiers::CONTROL
    };
    let before = ui.view().value.ime_snapshot().unwrap();
    for key in ["ArrowLeft", "ArrowRight", "Delete", "Backspace"] {
        ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
            KeyPhase::Down,
            key,
            word | Modifiers::SHIFT,
        )))
        .unwrap();
        assert_eq!(ui.view().value.ime_snapshot().unwrap(), before);
        assert_eq!(value(&ui), "草稿 ");
    }
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Commit("你好".into())))
        .unwrap();
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Backspace",
        word,
    )))
    .unwrap();
    assert_eq!(value(&ui), "草稿 你");
    shortcut(&mut ui, "z", Modifiers::empty());
    assert_eq!(value(&ui), "草稿 你好");
    shortcut(&mut ui, "z", Modifiers::empty());
    assert_eq!(value(&ui), "草稿 ");
}
