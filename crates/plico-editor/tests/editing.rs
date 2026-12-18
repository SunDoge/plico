#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
use plico_editor::{CodeEditor, CodeEditorState};
use plico_renderer::{
    ImeEvent, KeyEvent, KeyLocation, KeyPhase, Modifiers, PaintContext, Point, PointerButton,
    PointerPhase, TextContext, UiEvent, Widget, WidgetGeometry,
};

fn key(editor: &mut CodeEditor, name: &str, modifiers: Modifiers) {
    editor.handle_event(&UiEvent::Key(KeyEvent {
        phase: KeyPhase::Down,
        key: name.into(),
        key_without_modifiers: name.into(),
        code: String::new(),
        text: None,
        text_with_all_modifiers: None,
        location: KeyLocation::Standard,
        modifiers,
        repeat: false,
        synthetic: false,
    }));
}
fn prepare(editor: &mut CodeEditor, text: &mut TextContext) {
    editor.layout_changed(WidgetGeometry {
        content_size: [600., 240.],
        ..Default::default()
    });
    editor.prepare_for_event(text);
}
#[test]
fn edits_restore_selection_and_redo_branch_is_discarded() {
    let s = CodeEditorState::new("hello 世界");
    assert!(s.select(6, 12));
    s.insert("Plico");
    assert_eq!(s.text(), "hello Plico");
    assert!(s.undo());
    assert_eq!(s.text(), "hello 世界");
    assert_eq!(s.selection(), [6, 12]);
    assert!(s.redo());
    assert_eq!(s.text(), "hello Plico");
    assert!(s.undo());
    s.insert("Rust");
    assert!(!s.redo());
    assert_eq!(s.text(), "hello Rust");
}
#[test]
fn utf8_boundaries_and_grapheme_deletion() {
    let s = CodeEditorState::new("中👨‍👩‍👧‍👦e\u{301}");
    assert!(!s.select(1, 0));
    assert!(!s.select(usize::MAX, 0));
    let end = s.text().len();
    s.select(end, end);
    let mut e = CodeEditor::new(s.clone());
    key(&mut e, "Backspace", Modifiers::empty());
    assert_eq!(s.text(), "中👨‍👩‍👧‍👦");
    key(&mut e, "Backspace", Modifiers::empty());
    assert_eq!(s.text(), "中");
}
#[test]
fn ime_updates_do_not_edit_document_and_commit_is_one_undo() {
    let s = CodeEditorState::new("abc");
    s.select(1, 2);
    let mut e = CodeEditor::new(s.clone());
    e.handle_event(&UiEvent::Ime(ImeEvent::Preedit {
        text: "ni".into(),
        cursor: Some((2, 2)),
    }));
    e.handle_event(&UiEvent::Ime(ImeEvent::Preedit {
        text: "你".into(),
        cursor: Some((3, 3)),
    }));
    assert_eq!(s.text(), "abc");
    assert_eq!(s.revision(), 0);
    e.handle_event(&UiEvent::Ime(ImeEvent::Commit("你".into())));
    assert_eq!(s.text(), "a你c");
    assert!(s.undo());
    assert_eq!(s.text(), "abc");
    assert!(!s.undo());
}

#[test]
fn ime_range_deletion_preserves_the_selection_and_undo() {
    let state = CodeEditorState::new("😀xy文");
    assert!(state.select(6, 5));
    let mut editor = CodeEditor::new(state.clone());
    editor.handle_event(&UiEvent::Ime(ImeEvent::DeleteRange {
        offset: -5,
        length: 4,
    }));
    assert_eq!(state.text(), "xy文");
    assert_eq!(state.selection(), [2, 1]);
    assert!(state.undo());
    assert_eq!(state.text(), "😀xy文");
    assert_eq!(state.selection(), [6, 5]);

    editor.handle_event(&UiEvent::Ime(ImeEvent::CommitWithSelection {
        text: "漢".into(),
        selection: plico::ImeCommitSelection {
            anchor: 3,
            caret: -1,
        },
    }));
    assert_eq!(state.text(), "😀x漢文");
    assert_eq!(state.selection(), [11, 4]);
    assert!(state.undo());
    assert!(state.redo());
    assert_eq!(state.selection(), [11, 4]);
}
#[test]
fn lost_focus_discards_composition_and_clipboard_uses_selection() {
    let s = CodeEditorState::new("alpha\nbeta");
    s.select(0, 5);
    let mut e = CodeEditor::new(s.clone());
    e.focus_changed(true);
    let mut tcx = TextContext::new();
    prepare(&mut e, &mut tcx);
    assert_eq!(e.ime_state().unwrap().selection_utf16, 0..5);
    e.handle_event(&UiEvent::Ime(ImeEvent::Preedit {
        text: "临时".into(),
        cursor: None,
    }));
    e.focus_changed(false);
    assert!(e.ime_state().is_none());
    assert_eq!(s.text(), "alpha\nbeta");
    e.handle_event(&UiEvent::Paste("gamma".into()));
    assert_eq!(s.text(), "gamma\nbeta");
}
#[test]
fn click_hit_testing_uses_shaped_positions_after_edit_without_paint() {
    let s = CodeEditorState::new("abc世界");
    let mut e = CodeEditor::new(s.clone());
    let mut tcx = TextContext::new();
    prepare(&mut e, &mut tcx);
    e.handle_event(&UiEvent::TextInput("XYZ".into()));
    e.prepare_for_event(&mut tcx);
    e.handle_event(&pointer_events::event(
        PointerPhase::Down,
        Point { x: 60., y: 15. },
        Some(PointerButton::Primary),
        1,
        Modifiers::empty(),
    ));
    assert_eq!(s.selection(), [0, 0]);
    e.handle_event(&UiEvent::TextInput("!".into()));
    assert_eq!(s.text(), "!XYZabc世界");
}
#[test]
fn paint_highlight_and_scroll_only_visible_lines() {
    let s = CodeEditorState::new(
        &(0..1000)
            .map(|n| format!("let number_{n} = {n};\n"))
            .collect::<String>(),
    );
    let mut e = CodeEditor::new(s.clone());
    let mut tcx = TextContext::new();
    prepare(&mut e, &mut tcx);
    let mut paint = PaintContext::new(600., 240., 2., &mut tcx);
    e.paint(&mut paint);
    assert!(!paint.finish().commands.is_empty());
    let end = s.text().len();
    s.select(end, end);
    key(&mut e, "End", Modifiers::empty());
    e.prepare_for_event(&mut tcx);
    assert!(e.scroll_offset()[1] > 10000.);
    assert_eq!(s.text().lines().count(), 1000);
}

#[test]
fn deletion_undo_restores_caret_and_page_motion_keeps_visual_column() {
    let text = (0..40).map(|_| "abcdefghij\n").collect::<String>();
    let s = CodeEditorState::new(&text);
    s.select(5, 5);
    let mut e = CodeEditor::new(s.clone());
    let mut tcx = TextContext::new();
    prepare(&mut e, &mut tcx);
    key(&mut e, "Backspace", Modifiers::empty());
    assert_eq!(s.selection(), [4, 4]);
    assert!(s.undo());
    assert_eq!(s.selection(), [5, 5]);
    assert_eq!(s.text(), text);
    e.prepare_for_event(&mut tcx);
    key(&mut e, "PageDown", Modifiers::empty());
    e.prepare_for_event(&mut tcx);
    let expected_row = (240_f32 / 23.).floor() as usize;
    assert_eq!(
        s.selection(),
        [expected_row * 11 + 5, expected_row * 11 + 5]
    );
}

#[test]
fn composition_replacing_multiple_lines_shapes_without_changing_document() {
    let s = CodeEditorState::new("first\nsecond\nthird");
    s.select(2, 11);
    let mut e = CodeEditor::new(s.clone());
    e.focus_changed(true);
    e.handle_event(&UiEvent::Ime(ImeEvent::Preedit {
        text: "中文".into(),
        cursor: Some((0, 3)),
    }));
    let mut tcx = TextContext::new();
    prepare(&mut e, &mut tcx);
    let mut paint = PaintContext::new(600., 240., 1., &mut tcx);
    e.paint(&mut paint);
    assert!(!paint.finish().commands.is_empty());
    assert_eq!(s.text(), "first\nsecond\nthird");
    e.handle_event(&UiEvent::Ime(ImeEvent::Commit("中文".into())));
    assert_eq!(s.text(), "fi中文d\nthird");
    assert!(s.undo());
    assert_eq!(s.text(), "first\nsecond\nthird");
}

#[test]
fn native_queries_bound_context_and_preserve_absolute_composition_offsets() {
    let prefix = "左😀\n".repeat(1800);
    let base = prefix.encode_utf16().count();
    let state = CodeEditorState::new(&format!("{prefix}选中右"));
    state.select(prefix.len(), prefix.len() + 6);
    let mut editor = CodeEditor::new(state);
    editor.focus_changed(true);
    prepare(&mut editor, &mut TextContext::new());
    editor.handle_event(&UiEvent::Ime(ImeEvent::Preedit {
        text: "😀拼".into(),
        cursor: Some((7, 4)),
    }));
    let snapshot = editor.ime_state().unwrap();
    assert!(snapshot.surrounding_text.len() < 4000);
    assert_eq!(
        &snapshot.surrounding_text[snapshot.surrounding_cursor..],
        "右"
    );
    assert_eq!(snapshot.selection_utf16, base + 2..base + 3);
    assert!(snapshot.selection_reversed);
    assert_eq!(snapshot.marked_range_utf16, Some(base..base + 3));
    let result = editor.ime_query_text(base + 1..base + 3).unwrap();
    assert_eq!(result.value, "😀拼");
    assert_eq!(result.actual_range, Some(base..base + 3));
    assert_eq!(editor.ime_text_for_range(0..3).as_deref(), Some("左😀"));
}

#[test]
fn ime_geometry_uses_visible_lines_and_virtual_utf16_offsets() {
    let prefix = "old\n".repeat(70);
    let state = CodeEditorState::new(&format!("{prefix}a旧\nz"));
    let start = prefix.len() + 1;
    state.select(start, start + "旧".len());
    let mut editor = CodeEditor::new(state.clone());
    let mut text = TextContext::new();
    editor.focus_changed(true);
    prepare(&mut editor, &mut text);
    editor.handle_event(&UiEvent::Ime(ImeEvent::Preedit {
        text: "😀拼".into(),
        cursor: Some((4, 4)),
    }));
    editor.prepare_for_event(&mut text);
    assert!(editor.ime_bounds_for_range(0..1).is_none());
    let mark = editor.ime_query_bounds(start + 1..start + 3).unwrap();
    assert_eq!(mark.actual_range, Some(start..start + 3));
    assert!(mark.value[2] - mark.value[0] > 1.);
    for offset in [start, start + 2, start + 3] {
        let [x, y, _, bottom] = editor.ime_bounds_for_range(offset..offset).unwrap();
        assert_eq!(
            editor.ime_character_index_for_point(Point {
                x: f64::from(x + 0.1),
                y: f64::from((y + bottom) * 0.5)
            }),
            Some(offset)
        );
    }
    let cross = editor.ime_query_bounds(start..start + 5).unwrap();
    assert_eq!(cross.actual_range, Some(start..start));
    state.insert("different");
    assert!(editor.ime_bounds_for_range(start..start + 1).is_none());
}

#[test]
fn overview_scroll_drag_semantic_revision_and_pinned_header() {
    use plico_editor::{EditorViewport, SemanticToken};
    let doc = CodeEditorState::new(&format!("fn main() {{\n{}}}", "  work();\n".repeat(300)));
    let viewport = EditorViewport::default();
    let mut e = CodeEditor::new(doc.clone())
        .viewport(viewport.clone())
        .minimap(true)
        .sticky_scroll(true);
    let mut tcx = TextContext::new();
    prepare(&mut e, &mut tcx);
    let token = SemanticToken {
        range: 3..7,
        color: [210, 50, 25, 255],
    };
    assert!(doc.set_semantic_tokens(0, vec![token.clone()]));
    assert!(!doc.set_semantic_tokens(0, vec![token.clone(), token.clone()]));
    assert!(!e.poll_async_changes().is_empty());
    viewport.scroll_to_line(100);
    e.prepare_for_event(&mut tcx);
    let snap = viewport.snapshot();
    assert!(snap.visible.contains(&100));
    assert_eq!(snap.pinned, [0]);
    let mut paint = PaintContext::new(600., 240., 1., &mut tcx);
    e.paint(&mut paint);
    assert!(paint.finish().commands.len() < 1000);
    let pointer = |phase, y| {
        pointer_events::event(
            phase,
            Point { x: 570., y },
            Some(PointerButton::Primary),
            1,
            Modifiers::empty(),
        )
    };
    e.handle_event(&pointer(PointerPhase::Down, 160.));
    e.prepare_for_event(&mut tcx);
    let clicked = viewport.snapshot().visible.start;
    assert!(clicked > 100);
    e.handle_event(&pointer(PointerPhase::Move, 190.));
    e.handle_event(&pointer(PointerPhase::Up, 190.));
    e.prepare_for_event(&mut tcx);
    assert!(viewport.snapshot().visible.start > clicked);
    assert_eq!(doc.selection(), [0, 0]);
    doc.insert("中");
    assert!(!doc.set_semantic_tokens(0, vec![token]));
    assert!(!doc.set_semantic_tokens(
        1,
        vec![SemanticToken {
            range: 1..3,
            color: [0; 4]
        }]
    ));
}
