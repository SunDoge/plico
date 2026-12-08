#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
use plico_editor::{
    CodeEditor, CodeEditorState, DiffDocument, DiffReviewAction, DiffState,
    retained_diff::diff_view,
};
use plico_renderer::{
    ImeEvent, KeyEvent, KeyLocation, KeyPhase, Modifiers, Point, PointerButton, PointerPhase,
    SemanticRole, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};
use std::{cell::RefCell, rc::Rc, time::Duration};

#[test]
fn review_restores_one_range_and_preserves_caret_and_undo_history() {
    let new = CodeEditorState::new("a\n新内容\nc\n");
    let tail = new.text().find('c').unwrap();
    new.select(tail, tail);
    let mut diff = DiffState::from_editor("a\nb\nc\n", new.clone());

    let request = diff.review_request(0, DiffReviewAction::Revert).unwrap();
    assert!(diff.finish_review(request.resolve()));
    assert_eq!(new.text(), "a\nb\nc\n");
    assert_eq!(new.selection(), [4, 4]);
    assert!(diff.document().hunks().is_empty());
    assert!(!diff.refresh_document());

    assert!(new.undo());
    assert_eq!(new.selection(), [tail, tail]);
    assert!(diff.refresh_document());
    assert_eq!(diff.document().new_text(), "a\n新内容\nc\n");
    assert_eq!(diff.document().hunks().len(), 1);
    assert!(new.redo());
    assert_eq!(new.selection(), [4, 4]);
    assert!(diff.refresh_document());
    assert!(diff.document().hunks().is_empty());
}

#[test]
fn pending_reviews_cannot_replace_an_unobserved_editor_revision() {
    for action in [DiffReviewAction::Keep, DiffReviewAction::Revert] {
        let new = CodeEditorState::new("a\nx\n");
        let mut diff = DiffState::from_editor("a\nb\n", new.clone());
        let result = diff.review_request(0, action).unwrap().resolve();
        new.insert("latest ");
        assert!(!diff.finish_review(result));
        assert_eq!(new.text(), "latest a\nx\n");
        assert!(diff.refresh_document());
        assert_eq!(diff.document().old_text(), "a\nb\n");
        assert_eq!(diff.document().new_text(), "latest a\nx\n");
    }
}

#[test]
fn editor_line_reviews_handle_final_newlines_and_empty_documents() {
    for (old, new) in [("a\n", "a"), ("a", "a\n"), ("", "a"), ("a", "")] {
        for action in [DiffReviewAction::Keep, DiffReviewAction::Revert] {
            let editor = CodeEditorState::new(new);
            let mut diff = DiffState::from_editor(old, editor.clone());
            assert_eq!(diff.document().hunks().len(), 1, "{old:?} {new:?}");
            let result = diff.review_request(0, action).unwrap().resolve();
            assert!(diff.finish_review(result));
            let expected = if action == DiffReviewAction::Keep {
                new
            } else {
                old
            };
            assert_eq!(diff.document().old_text(), expected);
            assert_eq!(diff.document().new_text(), expected);
            assert_eq!(editor.text(), expected);
            assert!(diff.document().hunks().is_empty());
        }
    }
}

#[test]
fn live_reviews_keep_the_editors_line_ending_convention() {
    let editor = CodeEditorState::new("a\r\n");
    let diff = DiffState::from_editor("a\n", editor);
    assert!(diff.document().hunks().is_empty());

    let editor = CodeEditorState::new("start\r\nnew\r\nend\r\n");
    let mut diff = DiffState::from_editor("start\noriginal\nline\nend\n", editor.clone());
    let restore = diff.review_request(0, DiffReviewAction::Revert).unwrap();
    assert!(diff.finish_review(restore.resolve()));
    assert_eq!(editor.text(), "start\r\noriginal\r\nline\r\nend\r\n");
    assert_eq!(diff.document().new_text(), editor.text());
    assert!(diff.document().hunks().is_empty());
}

#[test]
fn replacing_the_comparison_detaches_the_previous_editor() {
    let editor = CodeEditorState::new("new");
    let mut diff = DiffState::from_editor("old", editor.clone());
    diff.set_document(DiffDocument::new("original", "updated"));
    editor.insert("unrelated");
    assert!(!diff.refresh_document());
    assert_eq!(diff.document().new_text(), "updated");
}

struct EditorView {
    diff: DiffState,
    editor: Option<Rc<RefCell<CodeEditor>>>,
}

impl TreeView for EditorView {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().show(ui, |ui| {
            diff_view(ui, &mut self.diff, 330.);
            if let Some(editor) = &self.editor {
                hosted(editor)
                    .aria_label("Editor")
                    .width_full()
                    .height(140.)
                    .show(ui);
            }
        });
    }
}

#[test]
fn a_new_earlier_hunk_preserves_the_revealed_context_of_a_separate_gap() {
    let lines: Vec<_> = (0..40).map(|i| format!("line {i}\n")).collect();
    let old = lines.concat();
    let mut changed = lines.clone();
    changed[7] = "first change\n".into();
    changed[22] = "second change\n".into();
    let editor = CodeEditorState::new(&changed.concat());
    let mut ui = TreeTester::with_viewport(
        EditorView {
            diff: DiffState::from_editor(old, editor.clone()),
            editor: None,
        },
        Size::new(620., 500.),
    );
    assert!(ui.settle_for(60, Duration::from_millis(16)));
    assert!(ui.find("line 11").is_none());
    ui.click("8 unchanged lines");
    assert!(ui.settle_for(60, Duration::from_millis(16)));
    assert!(ui.find("line 11").is_some());

    editor.select(0, lines[0].len());
    editor.insert("new change\n");
    ui.source.request_rebuild();
    ui.frame();
    assert!(ui.settle_for(60, Duration::from_millis(16)));
    assert_eq!(ui.view().diff.document().hunks().len(), 3);
    assert!(ui.find("line 11").is_some());
}

#[test]
fn host_editor_events_refresh_the_live_diff_on_the_next_frame() {
    let editor = CodeEditorState::new("a\n");
    let mut ui = TreeTester::with_viewport(
        EditorView {
            diff: DiffState::from_editor("a\n", editor.clone()),
            editor: Some(Rc::new(RefCell::new(CodeEditor::new(editor.clone())))),
        },
        Size::new(620., 500.),
    );
    let [x, y, ..] = ui
        .semantics()
        .node_by_role(SemanticRole::TextInput, "Editor", None)
        .unwrap()
        .bounds;
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        ui.source.dispatch(
            &mut ui.text,
            pointer_events::event(
                phase,
                Point {
                    x: f64::from(x) + 60.,
                    y: f64::from(y) + 12.,
                },
                Some(PointerButton::Primary),
                u32::from(phase == PointerPhase::Down),
                Modifiers::empty(),
            ),
        );
    }
    ui.source.dispatch(
        &mut ui.text,
        UiEvent::Ime(ImeEvent::Preedit {
            text: "更".into(),
            cursor: None,
        }),
    );
    ui.frame();
    assert!(ui.view().diff.document().hunks().is_empty());

    ui.source
        .dispatch(&mut ui.text, UiEvent::Ime(ImeEvent::Commit("更新".into())));
    ui.frame();
    assert_eq!(ui.view().diff.document().new_text(), "更新a\n");

    ui.source.dispatch(
        &mut ui.text,
        UiEvent::Key(KeyEvent {
            phase: KeyPhase::Down,
            key: "z".into(),
            key_without_modifiers: "z".into(),
            code: "KeyZ".into(),
            text: None,
            text_with_all_modifiers: None,
            location: KeyLocation::Standard,
            modifiers: if cfg!(target_os = "macos") {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            },
            repeat: false,
            synthetic: false,
        }),
    );
    ui.frame();
    assert_eq!(editor.text(), "a\n");
    assert!(ui.view().diff.document().hunks().is_empty());
}
