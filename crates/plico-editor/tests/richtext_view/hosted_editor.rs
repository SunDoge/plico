use super::*;

#[test]
fn hosted_read_only_editor_keeps_focusable_multiline_semantics_and_tab_order() {
    let document = Document::new(Text::from_markdown("- [ ] Test\n- [x] Done"));
    let mut editor = RichTextEditor::new(document.clone());
    editor.set_read_only(true);
    let mut host = host(editor);
    let mut frames = EditorFrames::new(&mut host, 260);
    frames.draw(&mut host);
    let snapshot = host.semantic_snapshot().unwrap();
    let note = snapshot.expect_node(SemanticRole::TextInput, "Note");
    assert!(note.states.multiline && note.states.read_only);
    assert!(!note.disabled);
    assert!(host.handle_semantic_action(SemanticAction::Focus { target: note.id }));
    assert_eq!(host.semantics().focus, Some(note.id));
    assert!(host.ime_state().is_none());
    assert_eq!(
        host.handle_event(key("Tab", Modifiers::empty())).text_input,
        Some(false)
    );
    frames.draw(&mut host);
    let snapshot = host.semantic_snapshot().unwrap();
    let after = snapshot.expect_node(SemanticRole::Button, "After");
    assert_eq!(snapshot.focus, Some(after.id));
    assert_eq!(document.text().paragraph(0).unwrap().style.indent, 0);
}

#[test]
fn hosted_editor_focus_routes_key_and_exposes_current_value() {
    let document = Document::new(Text::new("selected"));
    document.set_selection(0, 8);
    let mut host = host(RichTextEditor::new(document.clone()));
    let mut frames = EditorFrames::new(&mut host, 200);
    frames.draw(&mut host);
    let note_id = focus_note(&mut host);
    let format = host
        .semantics()
        .expect_node(SemanticRole::Button, "Format")
        .bounds;
    for event in UiEvent::click(plico_renderer::Point::center_of(format)) {
        assert_eq!(host.handle_event(event).text_input, Some(true));
    }
    let primary = Modifiers::PRIMARY;
    assert!(host.handle_event(key("b", primary)).handled);
    assert_eq!(
        document.formatting().inline(InlineFormat::Bold),
        plico_editor::richtext::FormatState::On
    );
    assert!(host.handle_event(UiEvent::TextInput("编辑".into())).handled);
    frames.draw(&mut host);
    let snapshot = host.semantic_snapshot().unwrap();
    assert_eq!(snapshot.focus, Some(note_id));
    assert_eq!(
        snapshot
            .expect_node(SemanticRole::TextInput, "Note")
            .value
            .as_deref(),
        Some("编辑")
    );
}

#[test]
fn tab_follows_window_order_and_list_indentation_stays_in_the_editor() {
    let document = Document::new(Text::new("Note"));
    let mut host = host(RichTextEditor::new(document.clone()));
    let mut frames = EditorFrames::new(&mut host, 260);
    frames.draw(&mut host);
    for (label, modifiers, ime) in [
        ("Format", Modifiers::empty(), false),
        ("Note", Modifiers::empty(), true),
        ("After", Modifiers::empty(), false),
        ("Note", Modifiers::SHIFT, true),
    ] {
        let response = host.handle_event(key("Tab", modifiers));
        assert!(response.handled);
        assert_eq!(response.text_input, Some(ime));
        frames.draw(&mut host);
        let snapshot = host.semantic_snapshot().unwrap();
        let focus = snapshot.focus.unwrap();
        let node = snapshot
            .exposed_nodes()
            .into_iter()
            .find(|node| node.id == focus)
            .unwrap();
        assert_eq!(node.label.as_deref(), Some(label));
    }
    document.toggle_list(ListKind::Bullets);
    let response = host.handle_event(key("Tab", Modifiers::empty()));
    assert!(response.handled && response.text_input == Some(true));
    assert_eq!(document.text().paragraph(0).unwrap().style.indent, 1);
    assert_eq!(host.ime_state().unwrap().surrounding_text, "Note");
}

#[test]
fn accessible_rich_text_exposes_graphemes_formats_and_revision_checked_selection() {
    let document = Document::new(Text::new("A😀e\u{301}\nB").format(1..2, |attrs| {
        attrs.weight = 700;
        attrs.underline = true;
    }));
    let mut editor = RichTextEditor::new(document.clone());
    editor.set_read_only(true);
    let mut host = host(editor);
    let mut frames = EditorFrames::new(&mut host, 260);
    frames.draw(&mut host);
    let snapshot = host.semantic_snapshot().unwrap();
    let target = snapshot.expect_node(SemanticRole::TextInput, "Note").id;
    let accessible = &snapshot.input_text[&target];
    let values: String = accessible
        .runs
        .iter()
        .map(|run| run.value.as_str())
        .collect();
    assert_eq!(values, "A😀e\u{301}\nB");
    assert_eq!(accessible.runs[1].value, "😀");
    assert_eq!(accessible.runs[1].character_lengths, [4]);
    assert_eq!(accessible.runs[1].font_weight, 700);
    assert!(accessible.runs[1].underline);
    assert_eq!(accessible.runs[2].character_lengths, [3, 1]);

    let select = |revision| SemanticAction::SetTextSelection {
        target,
        revision,
        selection: [4, 1],
    };
    assert!(host.handle_semantic_action(select(accessible.revision)));
    assert_eq!(document.selection(), [4, 1]);
    let updated = host.semantics();
    let updated = &updated.input_text[&target];
    assert_eq!(updated.selection, [4, 1]);
    assert!(std::sync::Arc::ptr_eq(&accessible.runs, &updated.runs));

    document.set_text(Text::new("changed"));
    assert!(!host.handle_semantic_action(select(accessible.revision)));
}
