use plico::prelude::*;
use plico_editor::{
    CodeEditor, CodeEditorState, DiffDocument, DiffReviewAction, DiffState, diff_view,
};
use plico_renderer::{
    FrameSource, ImeEvent, KeyEvent, KeyLocation, KeyPhase, Point, PointerButton, PointerEvent,
    PointerPhase, TextContext, UiEvent,
};
use plico_runtime::{HostView, SurfaceSource, testing::Tester};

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

struct EditorView(DiffState);

impl HostView for EditorView {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        diff_view(cx, &mut self.0, 330.);
        column(cx)
            .key("editor")
            .width_percent(100.)
            .height(140.)
            .end();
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
    let mut ui = Tester::new(
        EditorView(DiffState::from_editor(old, editor.clone())),
        620,
        500,
    )
    .unwrap();
    ui.settle().unwrap();
    assert!(ui.find_at("line 11", Some(0)).is_err());
    ui.click("8 unchanged lines").unwrap();
    ui.settle().unwrap();
    assert!(ui.find_at("line 11", Some(0)).is_ok());

    editor.select(0, lines[0].len());
    editor.insert("new change\n");
    ui.update_view(|_| {}).unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().0.document().hunks().len(), 3);
    assert!(ui.find_at("line 11", Some(0)).is_ok());
}

#[test]
fn host_editor_events_refresh_the_live_diff_on_the_next_frame() {
    let editor = CodeEditorState::new("a\n");
    let mut source = SurfaceSource::new(
        EditorView(DiffState::from_editor("a\n", editor.clone())),
        CodeEditor::new(editor.clone()),
        "editor",
    );
    let mut text = TextContext::new();
    source.build_frame(&mut text, 620, 500);
    let [x, y, _, _] = source.viewport_rect().unwrap();
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: Point {
                x: f64::from(x) + 60.,
                y: f64::from(y) + 12.,
            },
            button: Some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }));
    }
    source.handle_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "更".into(),
        cursor: None,
    }));
    source.build_frame(&mut text, 620, 500);
    assert!(source.source.view().0.document().hunks().is_empty());

    source.handle_event(UiEvent::Ime(ImeEvent::Commit("更新".into())));
    source.build_frame(&mut text, 620, 500);
    assert_eq!(source.source.view().0.document().new_text(), "更新a\n");

    source.handle_event(UiEvent::Key(KeyEvent {
        phase: KeyPhase::Down,
        key: "z".into(),
        key_without_modifiers: "z".into(),
        code: "KeyZ".into(),
        text: None,
        text_with_all_modifiers: None,
        location: KeyLocation::Standard,
        modifiers: Modifiers::CONTROL,
        repeat: false,
        synthetic: false,
    }));
    source.build_frame(&mut text, 620, 500);
    assert_eq!(editor.text(), "a\n");
    assert!(source.source.view().0.document().hunks().is_empty());
}
