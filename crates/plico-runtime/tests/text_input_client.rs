#[path = "text_input_client/builtin_geometry.rs"]
mod builtin_geometry;
#[path = "text_input_client/queries.rs"]
mod queries;
use plico::prelude::*;
use plico_renderer::{
    FrameSource, ImeEvent, Point, PointerButton, PointerEvent, PointerPhase, SemanticAction,
    SemanticRole, TextContext, UiEvent,
};
use plico_runtime::{HostView, Source};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[test]
fn accessibility_edits_the_application_document_and_replaces_its_utf16_selection() {
    use plico::TextReplacement;

    #[derive(Default)]
    struct Document(TextBuffer);
    impl TextInputClient for Document {
        fn snapshot(&self) -> TextInputSnapshot {
            TextInputSnapshot {
                selection: self.0.selection_utf16(),
                ..TextInputSnapshot::default()
            }
        }
        fn edit(&self, _: TextClientEdit) {}
        fn accessible_text_value(&self) -> Option<String> {
            self.0.text()
        }
        fn accessible_text_selection_revision(&self) -> Option<u64> {
            Some(self.0.value_revision())
        }
        fn set_accessible_text_selection(&self, revision: u64, selection: [usize; 2]) -> bool {
            if revision != self.0.value_revision() {
                return false;
            }
            let [anchor, head] = self.0.with_value(|value| {
                selection.map(|offset| {
                    let mut utf16 = 0;
                    value
                        .char_indices()
                        .find_map(|(byte, ch)| {
                            let previous = utf16;
                            utf16 += ch.len_utf16();
                            (offset <= previous).then_some(byte)
                        })
                        .unwrap_or(value.len())
                })
            });
            self.0.edit(plico::InputEdit::SelectRange(anchor, head));
            true
        }
        fn supports_accessible_text_replacement(&self) -> bool {
            true
        }
        fn replace_accessible_text(&self, range: TextReplacement, text: &str) {
            let text = zeroize::Zeroizing::new(text.to_owned());
            let edit = match range {
                TextReplacement::All => plico::InputEdit::ReplaceAll(text),
                TextReplacement::Selection => plico::InputEdit::Insert(text),
            };
            self.0.edit(edit);
        }
    }
    struct DocumentView {
        document: Arc<Document>,
        disabled: bool,
    }
    impl HostView for DocumentView {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx)
                .width(250.)
                .height(80.)
                .disabled(self.disabled)
                .text_input_client("Document", self.document.clone())
                .end();
        }
    }
    let document = Arc::new(Document::default());
    let buffer = document.0.clone();
    buffer.set("A😀bc".to_owned().into());
    let mut ui = Source::new(DocumentView {
        document,
        disabled: false,
    });
    let mut text = TextContext::new();
    ui.prepare_layout(&mut text, (360, 160)).unwrap();
    let tree = ui.semantics();
    let field = tree
        .node_by_role(SemanticRole::TextInput, "Document", None)
        .unwrap();
    assert!(field.states.text_editable);
    assert_eq!(field.value.as_deref(), Some("A😀bc"));
    let replace = |range, text: &str| SemanticAction::ReplaceText {
        target: field.id,
        range,
        text: text.into(),
    };
    assert!(ui.handle_semantic_action(replace(TextReplacement::All, "你😀")));
    ui.prepare_layout(&mut text, (360, 160)).unwrap();
    assert_eq!(ui.semantics().focus, Some(field.id));
    assert_eq!(buffer.text().as_deref(), Some("你😀"));
    let selection_tree = ui.semantics();
    let revision = selection_tree.input_text[&field.id].revision;
    assert!(ui.handle_semantic_action(SemanticAction::SetTextSelection {
        target: field.id,
        revision,
        selection: [2, 1],
    }));
    assert_eq!(buffer.selection_utf16(), 1..3);
    assert_eq!(buffer.selection_bytes(), ("你".len(), "你😀".len()));
    assert!(ui.handle_semantic_action(replace(TextReplacement::Selection, "X")));
    assert_eq!(buffer.text().as_deref(), Some("你X"));
    assert!(
        !ui.handle_semantic_action(SemanticAction::SetTextSelection {
            target: field.id,
            revision,
            selection: [1, 2],
        })
    );

    ui.update(|view| view.disabled = true);
    ui.prepare_layout(&mut text, (360, 160)).unwrap();
    assert!(!ui.handle_semantic_action(replace(TextReplacement::All, "blocked")));
    assert_eq!(buffer.text().as_deref(), Some("你X"));
}

#[test]
fn accessible_client_rectangles_follow_the_editor_layout_and_utf16_offsets() {
    #[derive(Default)]
    struct Document(Mutex<Option<Arc<[TextInputCharacterRect]>>>);
    impl TextInputClient for Document {
        fn snapshot(&self) -> TextInputSnapshot {
            TextInputSnapshot {
                multiline: true,
                ..Default::default()
            }
        }
        fn edit(&self, _: TextClientEdit) {}
        fn accessible_text_value(&self) -> Option<String> {
            Some("A😀אב".into())
        }
        fn accessible_text_selection_revision(&self) -> Option<u64> {
            Some(7)
        }
        fn accessible_character_rects(
            &self,
            revision: u64,
        ) -> Option<Arc<[TextInputCharacterRect]>> {
            assert_eq!(revision, 7);
            self.0.lock().unwrap().clone()
        }
    }
    struct DocumentView {
        document: Arc<Document>,
        x: f32,
    }
    impl HostView for DocumentView {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx)
                .width(250.)
                .height(80.)
                .padding(12.)
                .translate(self.x, 10.)
                .text_input_client("Document", self.document.clone())
                .end();
        }
    }
    let rectangles = |dy| {
        [
            TextInputCharacterRect {
                offset: 0,
                line: 0,
                bounds: [2., 2. + dy, 9., 12. + dy],
                right_to_left: false,
            },
            TextInputCharacterRect {
                offset: 1,
                line: 0,
                bounds: [9., 2. + dy, 23., 12. + dy],
                right_to_left: false,
            },
            TextInputCharacterRect {
                offset: 2,
                line: 0,
                bounds: [0., 0., 200., 40.],
                right_to_left: false,
            },
            TextInputCharacterRect {
                offset: 3,
                line: 1,
                bounds: [9., 14. + dy, 17., 24. + dy],
                right_to_left: true,
            },
            TextInputCharacterRect {
                offset: 4,
                line: 1,
                bounds: [2., 14. + dy, 9., 24. + dy],
                right_to_left: true,
            },
        ]
        .into()
    };
    let document = Arc::new(Document(Mutex::new(Some(rectangles(0.)))));
    let mut ui = Source::new(DocumentView { document, x: 20. });
    let mut context = TextContext::new();
    ui.prepare_layout(&mut context, (360, 160)).unwrap();
    let before = ui.semantics();
    let field = before
        .node_by_role(SemanticRole::TextInput, "Document", None)
        .unwrap();
    let old = &before.input_text[&field.id];
    let [ltr, rtl] = old.visible[0].runs.as_slice() else {
        panic!("expected two positioned runs");
    };
    assert_eq!(ltr.value, "A😀");
    assert!(ltr.ends_line);
    assert_eq!(ltr.geometry.as_ref().unwrap().bounds, [22., 12., 43., 22.]);
    let bidi = rtl.geometry.as_ref().unwrap();
    assert_eq!(rtl.start, 2);
    assert_eq!(bidi.positions, [0., 8.]);
    assert!(bidi.right_to_left);

    ui.update(|view| {
        view.x = 30.;
        *view.document.0.lock().unwrap() = Some(rectangles(-2.));
    });
    ui.prepare_layout(&mut context, (360, 160)).unwrap();
    let after = ui.semantics();
    let new = &after.input_text[&field.id];
    assert_eq!(new.revision, old.revision);
    assert!(Arc::ptr_eq(&old.runs, &new.runs));
    assert_eq!(
        new.visible[0].runs[0].geometry.as_ref().unwrap().bounds,
        [32., 10., 53., 20.]
    );

    ui.update(|view| *view.document.0.lock().unwrap() = None);
    ui.prepare_layout(&mut context, (360, 160)).unwrap();
    let offscreen = ui.semantics();
    assert!(offscreen.input_text[&field.id].visible.is_empty());
    assert_eq!(offscreen.input_text[&field.id].runs[0].value, "A😀אב");
}

#[derive(Default)]
struct Editor {
    edits: Mutex<Vec<TextClientEdit>>,
    keys: Mutex<Vec<String>>,
    no_ime: AtomicBool,
    caret: Option<[f64; 4]>,
}

impl TextInputClient for Editor {
    fn snapshot(&self) -> TextInputSnapshot {
        let marked = match self.edits.lock().unwrap().last() {
            Some(TextClientEdit::Preedit { text, .. }) if !text.is_empty() => {
                Some(3..3 + text.encode_utf16().count())
            }
            _ => None,
        };
        TextInputSnapshot {
            selection: 1..3,
            surrounding: "a💡".into(),
            surrounding_cursor: 5,
            surrounding_anchor: 1,
            marked_range: marked,
            caret: self.caret.or(Some([8., 5., 9., 22.])),
            multiline: true,
            ..TextInputSnapshot::default()
        }
    }

    fn edit(&self, edit: TextClientEdit) {
        self.edits.lock().unwrap().push(edit);
    }

    fn key(&self, key: &KeyEvent) -> bool {
        self.keys.lock().unwrap().push(key.key.to_string());
        key.key == "ArrowLeft"
    }

    fn input_method_enabled(&self) -> bool {
        !self.no_ime.load(Ordering::Relaxed)
    }
}

#[test]
fn composition_can_be_disabled_without_losing_direct_input() {
    let editor = Arc::new(Editor::default());
    let mut source = Source::new(Demo {
        editor: editor.clone(),
        mounted: true,
    });
    let mut text = TextContext::new();
    source.prepare_layout(&mut text, (360, 160)).unwrap();
    let target = source
        .semantics()
        .node_by_role(SemanticRole::TextInput, "Custom editor", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Focus { target }));
    preedit(&mut source);
    source.update(|view| view.editor.no_ime.store(true, Ordering::Relaxed));
    source.prepare_layout(&mut text, (360, 160)).unwrap();
    assert!(source.ime_state().is_none());
    assert_eq!(
        editor.edits.lock().unwrap().last(),
        Some(&TextClientEdit::Unmark)
    );
    assert_eq!(
        source
            .handle_event(UiEvent::Ime(ImeEvent::Commit("stale".into())))
            .text_input,
        Some(false)
    );
    assert_eq!(
        editor.edits.lock().unwrap().last(),
        Some(&TextClientEdit::Unmark)
    );
    assert!(source.handle_event(UiEvent::TextInput("j".into())).handled);
    assert_eq!(
        editor.edits.lock().unwrap().last(),
        Some(&TextClientEdit::Commit("j".into()))
    );
    source.update(|view| view.editor.no_ime.store(false, Ordering::Relaxed));
    source.prepare_layout(&mut text, (360, 160)).unwrap();
    assert!(source.ime_state().is_some());
}

#[test]
fn focus_reveals_the_application_caret_instead_of_the_document_box() {
    struct ScrollDemo(Arc<Editor>);
    impl HostView for ScrollDemo {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx)
                .width(184.)
                .height(80.)
                .scroll_y(true)
                .children(|cx| {
                    column(cx)
                        .height(300.)
                        .shrink(0.)
                        .text_input_client("Document", self.0.clone())
                        .end();
                });
        }
    }
    let editor = Editor {
        caret: Some([8., 205., 8., 222.]),
        ..Editor::default()
    };
    let mut source = Source::new(ScrollDemo(Arc::new(editor)));
    let mut text = TextContext::new();
    source.prepare_layout(&mut text, (360, 160)).unwrap();
    let target = source
        .semantics()
        .node_by_role(SemanticRole::TextInput, "Document", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Focus { target }));
    source.prepare_layout(&mut text, (360, 160)).unwrap();
    assert_eq!(source.ime_state().unwrap().cursor_area, [8., 63., 9., 80.]);
}

struct Demo {
    editor: Arc<Editor>,
    mounted: bool,
}

impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        if self.mounted {
            column(cx)
                .key("editor")
                .width(184.)
                .height(45.)
                .translate(20., 4.)
                .text_input_client("Custom editor", self.editor.clone())
                .children(|cx| {
                    text(cx, "Custom drawing");
                });
        }
        button(cx).text("Next");
    }
}

fn preedit(source: &mut Source<Demo>) {
    assert!(
        source
            .handle_event(UiEvent::Ime(ImeEvent::Preedit {
                text: "😀x".into(),
                cursor: Some((4, 5)),
            }))
            .handled
    );
}

#[test]
fn custom_client_routes_native_input_and_restarts_composition_on_rebinding() {
    let first = Arc::new(Editor::default());
    let second = Arc::new(Editor::default());
    let mut source = Source::new(Demo {
        editor: first.clone(),
        mounted: true,
    });
    let mut text = TextContext::new();
    source.prepare_layout(&mut text, (360, 160)).unwrap();
    assert!(source.ime_state().is_none());

    let snapshot = source.semantics();
    let editor = snapshot
        .node_by_role(SemanticRole::TextInput, "Custom editor", None)
        .unwrap();
    assert!(editor.states.multiline);
    let point = Point {
        x: f64::from(editor.bounds[0] + 12.),
        y: f64::from(editor.bounds[1] + 12.),
    };
    let down = source.handle_event(UiEvent::Pointer(PointerEvent {
        phase: PointerPhase::Down,
        position: point,
        button: Some(PointerButton::Primary),
        buttons: 1,
        modifiers: Modifiers::empty(),
        properties: Default::default(),
    }));
    assert!(down.handled);
    assert_eq!(down.text_input, Some(true));
    source.prepare_layout(&mut text, (360, 160)).unwrap();
    assert_eq!(
        source.pointer_cursor(),
        plico_renderer::style::CursorStyle::Text
    );
    let state = source.ime_state().unwrap();
    assert_eq!(state.cursor_area, [28., 9., 29., 26.]);
    assert_eq!(state.selection_utf16, 1..3);
    assert_eq!(state.surrounding_text, "a💡");
    assert_eq!((state.surrounding_cursor, state.surrounding_anchor), (5, 1));

    preedit(&mut source);
    assert_eq!(
        first.edits.lock().unwrap().last(),
        Some(&TextClientEdit::Preedit {
            text: "😀x".into(),
            selection: Some(2..3),
        })
    );
    assert_eq!(source.ime_state().unwrap().marked_range_utf16, Some(3..6));
    let left = || {
        UiEvent::Key(KeyEvent::logical(
            KeyPhase::Down,
            "ArrowLeft",
            Modifiers::empty(),
        ))
    };
    assert!(source.handle_event(left()).consume_key_text);
    assert!(first.keys.lock().unwrap().is_empty());
    assert!(
        source
            .handle_event(UiEvent::Ime(ImeEvent::Commit("文".into())))
            .handled
    );
    assert!(source.handle_event(left()).consume_key_text);
    assert_eq!(&*first.keys.lock().unwrap(), &["ArrowLeft"]);
    assert!(source.handle_event(UiEvent::Paste("paste".into())).handled);
    assert!(
        source
            .handle_event(UiEvent::Ime(ImeEvent::DeleteSurrounding {
                before_bytes: 4,
                after_bytes: 0,
            }))
            .handled
    );
    assert!(first.edits.lock().unwrap().ends_with(&[
        TextClientEdit::Commit("文".into()),
        TextClientEdit::Paste("paste".into()),
        TextClientEdit::DeleteSurrounding {
            before_bytes: 4,
            after_bytes: 0
        },
    ]));

    preedit(&mut source);
    source.prepare_layout(&mut text, (360, 160)).unwrap();
    assert_eq!(source.ime_state().unwrap().client_id, state.client_id);
    source.update(|view| view.editor = second.clone());
    source.prepare_layout(&mut text, (360, 160)).unwrap();
    assert_ne!(source.ime_state().unwrap().client_id, state.client_id);
    assert_eq!(
        first.edits.lock().unwrap().last(),
        Some(&TextClientEdit::Unmark)
    );
    assert!(second.edits.lock().unwrap().is_empty());

    preedit(&mut source);
    source.update(|view| view.mounted = false);
    source.prepare_layout(&mut text, (360, 160)).unwrap();
    assert!(source.ime_state().is_none());
    assert_eq!(
        second.edits.lock().unwrap().last(),
        Some(&TextClientEdit::Unmark)
    );
}
