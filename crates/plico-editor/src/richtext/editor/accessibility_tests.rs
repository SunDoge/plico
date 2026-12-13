use super::*;
use crate::richtext::Document;
use plico_renderer::TextContext;

fn wrapped_editor(repeats: usize) -> (RichTextEditor, TextContext) {
    let value = "Plico café עברית 日本語 e\u{301} 🙂 ".repeat(repeats);
    let mut editor = RichTextEditor::new(Document::new(Text::new(value)));
    let mut text = TextContext::new();
    editor.size = [320., 240.];
    editor.prepare(&mut text, &editor.view());
    (editor, text)
}

#[test]
fn scrolling_reuses_bidi_runs_but_resizing_reflows_them() {
    let (mut editor, mut text) = wrapped_editor(100);
    let first = editor.semantic_text();
    assert!(
        first.visible[0]
            .runs
            .iter()
            .any(|run| run.geometry.as_ref().is_some_and(|g| g.right_to_left))
    );
    editor.scroll += 21.25;
    editor.prepare(&mut text, &editor.view());
    let scrolled = editor.semantic_text();
    assert!(Arc::ptr_eq(
        &scrolled.visible[0].runs,
        &first.visible[0].runs
    ));
    assert_eq!(
        scrolled.visible[0].offset_y,
        first.visible[0].offset_y - 21.25
    );
    assert_ne!(scrolled.visible, first.visible);

    editor.size[0] = 500.;
    editor.prepare(&mut text, &editor.view());
    let resized = editor.semantic_text();
    assert!(!Arc::ptr_eq(
        &scrolled.visible[0].runs,
        &resized.visible[0].runs
    ));
    assert_ne!(
        scrolled.visible[0].runs.len(),
        resized.visible[0].runs.len()
    );
    assert!(Arc::ptr_eq(&scrolled.runs, &resized.runs));
}

#[test]
fn scrolled_accessibility_snapshot_matches_uncached_geometry() {
    let (mut editor, mut text) = wrapped_editor(2_000);
    editor.semantic_text();
    for offset in [11.5, 23., 460., 1_035.] {
        editor.scroll = offset;
        editor.prepare(&mut text, &editor.view());
        let reused = editor.semantic_text();
        editor
            .accessibility_text
            .borrow_mut()
            .as_mut()
            .unwrap()
            .visual
            .remove(&0)
            .unwrap();
        let rebuilt = editor.semantic_text();
        assert!(reused == rebuilt, "scroll offset {offset}");
    }
}
