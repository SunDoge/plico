use super::*;

#[test]
fn read_only_editor_preserves_selection_clipboard_and_links_without_editing() {
    use plico_renderer::{Point, platform::EffectPayload};

    let text = Text::from_html("<p><a href=\"https://example.com\">Guide</a></p>");
    let document = Document::new(text);
    let mut view = harness(document.clone(), [320., 120.]);
    let primary = Modifiers::PRIMARY;
    document.set_selection(0, 0);
    view.paint();
    let [x, y0, _, y1] = view.widget().ime_cursor_area().unwrap();
    view.widget_mut().set_read_only(true);
    view.paint();
    assert!(!view.widget().accepts_text_input());
    assert!(view.widget().ime_state().is_none());
    assert!(view.widget().ime_cursor_area().is_none());

    view.event(&key("ArrowRight", Modifiers::SHIFT));
    assert_eq!(document.selection(), [0, 1]);
    assert!(view.event(&key("a", primary)).selection_changed());
    assert_eq!(document.selection(), [0, 5]);
    let original = document.text();
    for event in [
        UiEvent::TextInput("text".into()),
        UiEvent::Paste("plain".into()),
        UiEvent::Ime(ImeEvent::Preedit {
            text: "draft".into(),
            cursor: None,
        }),
        UiEvent::Ime(ImeEvent::Commit("committed".into())),
        UiEvent::Ime(ImeEvent::DeleteSurrounding {
            before_bytes: 3,
            after_bytes: 0,
        }),
        key("x", primary),
        key("v", primary),
        key("v", primary | Modifiers::SHIFT),
        key("k", primary),
        key("b", primary),
        key("Backspace", Modifiers::empty()),
        key("Delete", Modifiers::empty()),
        key("Enter", Modifiers::empty()),
    ] {
        assert!(!view.event(&event).value_changed(), "{event:?}");
    }
    assert_eq!(document.text(), original);
    assert!(view.widget_mut().take_effect().is_none());

    assert!(view.event(&key("c", primary)).consumes_key_text());
    let EffectPayload::ClipboardWriteContent(clipboard) =
        view.widget_mut().take_effect().unwrap().payload
    else {
        panic!("expected clipboard write");
    };
    assert_eq!(clipboard.text.as_deref(), Some("Guide"));
    assert!(
        clipboard
            .html
            .unwrap()
            .contains("href=\"https://example.com\"")
    );

    for event in UiEvent::click(Point {
        x: f64::from(x) + 2.,
        y: f64::from((y0 + y1) / 2.),
    }) {
        view.event(&event);
    }
    assert_eq!(
        view.widget_mut().take_effect().unwrap().payload,
        EffectPayload::OpenUrl {
            url: "https://example.com".into()
        }
    );
}

#[test]
fn switching_to_read_only_discards_pending_paste_and_preedit() {
    use plico_renderer::platform::{ClipboardContent, EffectResult};

    let document = Document::new(Text::new("Original"));
    let mut view = harness(document.clone(), [320., 120.]);
    let primary = Modifiers::PRIMARY;
    view.event(&key("v", primary));
    let paste = view.widget_mut().take_effect().unwrap();
    view.event(&UiEvent::Ime(ImeEvent::Preedit {
        text: "uncommitted".into(),
        cursor: None,
    }));
    view.paint();
    assert!(
        view.widget()
            .ime_state()
            .unwrap()
            .marked_range_utf16
            .is_some()
    );

    view.widget_mut().set_read_only(true);
    view.widget_mut().set_read_only(false);
    view.paint();
    assert!(
        view.widget()
            .ime_state()
            .unwrap()
            .marked_range_utf16
            .is_none()
    );
    view.widget_mut()
        .complete_effect(
            paste.reply(EffectResult::ClipboardContent(ClipboardContent {
                text: Some("stale".into()),
                ..ClipboardContent::default()
            })),
        );
    assert_eq!(document.text().to_string(), "Original");
    view.event(&UiEvent::TextInput("!".into()));
    assert_ne!(document.text().to_string(), "Original");
}

#[test]
fn link_shortcut_preserves_selection_and_notifies_the_host_without_changing_text() {
    use plico_renderer::WidgetChanges;
    use std::{cell::Cell, rc::Rc};

    let document = Document::new(Text::new("https://example.com"));
    let selection = [document.text().len(), 0];
    document.set_selection(selection[0], selection[1]);
    let mut harness = harness(document.clone(), [320., 100.]);
    let primary = Modifiers::PRIMARY;

    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    harness
        .widget_mut()
        .on_link_command(move || counter.set(counter.get() + 1));
    let mut repeat = KeyEvent::logical(KeyPhase::Down, "k", primary);
    repeat.repeat = true;
    assert!(harness.event(&UiEvent::Key(repeat)).consumes_key_text());
    assert_eq!(calls.get(), 0);
    let result = harness.event(&key("k", primary));
    assert!(result.changes().contains(WidgetChanges::HOST_VIEW));
    assert!(result.consumes_key_text());
    assert!(!result.value_changed());
    assert_eq!(calls.get(), 1);
    assert_eq!(document.selection(), selection);
    assert!(document.text().attributes_at(0).link.is_empty());
}

#[test]
fn link_shortcut_links_selected_urls_by_default_and_keeps_undo() {
    let primary = Modifiers::PRIMARY;
    let document = Document::new(Text::new("https://example.com"));
    let mut view = harness(document.clone(), [320., 100.]);
    document.set_selection(0, document.text().len());
    assert!(view.event(&key("k", primary)).value_changed());
    assert_eq!(document.text().attributes_at(0).link, "https://example.com");
    assert!(document.undo());
    assert!(document.text().attributes_at(0).link.is_empty());

    document.set_text(Text::new("https://example.com followed by prose"));
    document.set_selection(0, document.text().len());
    assert!(!view.event(&key("k", primary)).value_changed());
    assert!(document.text().attributes_at(0).link.is_empty());
}

#[test]
fn native_composition_keeps_committed_text_and_uses_utf16_selection() {
    let document = Document::new(Text::new("a😀文"));
    document.set_selection(2, 1);
    let mut harness = harness(document.clone(), [320., 100.]);
    harness.paint();
    let original = harness.widget().ime_state().unwrap();
    assert_eq!(original.surrounding_text, "a😀文");
    assert_eq!(original.selection_utf16, 1..3);
    assert_eq!(original.surrounding_cursor, 1);
    assert_eq!(original.surrounding_anchor, 5);
    assert!(original.selection_reversed);

    harness.event(&UiEvent::Ime(ImeEvent::Preedit {
        text: "理由😀".into(),
        cursor: Some((0, 6)),
    }));
    let scene = harness.paint().flattened();
    assert!(
        scene
            .commands
            .iter()
            .any(|command| matches!(command, PaintCommand::GlyphRun { .. }))
    );
    assert_eq!(document.text().to_string(), "a😀文");
    let composing = harness.widget().ime_state().unwrap();
    assert_eq!(composing.marked_range_utf16, Some(1..5));
    assert!(composing.cursor_area[0] > original.cursor_area[0]);
    assert!(
        harness
            .event(&UiEvent::Ime(ImeEvent::Commit("理由".into())))
            .value_changed()
    );
    harness.paint();
    assert_eq!(document.text().to_string(), "a理由文");
    assert_eq!(
        harness.widget().ime_state().unwrap().marked_range_utf16,
        None
    );
    assert!(document.undo());
    assert_eq!(document.text().to_string(), "a😀文");
    assert_eq!(document.selection(), [2, 1]);
}

#[test]
fn narrow_paragraphs_support_visual_line_navigation_and_grapheme_deletion() {
    let document = Document::new(Text::new("one two three four five six\nlast e\u{301}"));
    document.set_selection(0, 0);
    let mut harness = harness(document.clone(), [114., 178.]);
    harness.paint();
    assert!(harness.event(&key("End", Modifiers::empty())).is_handled());
    let end_of_visual_line = document.selection()[1];
    assert!(end_of_visual_line > 0 && end_of_visual_line < 26);
    harness.paint();
    assert!(
        harness
            .event(&key("ArrowDown", Modifiers::SHIFT))
            .selection_changed()
    );
    assert!(document.selection()[1] > document.selection()[0]);
    let end = document.text().len();
    document.set_selection(end, end);
    harness.paint();
    assert!(
        harness
            .event(&key("Backspace", Modifiers::empty()))
            .value_changed()
    );
    assert_eq!(
        document.text().to_string(),
        "one two three four five six\nlast "
    );
    assert!(document.undo());
    assert_eq!(
        document.text().to_string(),
        "one two three four five six\nlast e\u{301}"
    );
}

#[test]
fn paragraph_keyboard_edits_preserve_structure_and_undo_atomically() {
    let document = Document::new(Text::from_paragraphs([Paragraph {
        style: ParagraphStyle {
            heading: 1,
            ..ParagraphStyle::default()
        },
        runs: vec![Run::new("Headline", Attributes::default())],
        ..Paragraph::default()
    }]));
    let mut view = harness(document.clone(), [280., 160.]);
    view.paint();
    assert!(
        view.event(&key("Enter", Modifiers::empty()))
            .value_changed()
    );
    let text = document.text();
    assert_eq!(text.paragraph(0).unwrap().style.heading, 1);
    assert_eq!(text.paragraph(1).unwrap().style.heading, 0);
    assert!(document.undo());
    assert_eq!(document.text().to_string(), "Headline");

    let document = Document::new(Text::from_paragraphs([Paragraph {
        style: ParagraphStyle {
            list: ListKind::Tasks,
            checked: true,
            indent: 1,
            ..ParagraphStyle::default()
        },
        ..Paragraph::default()
    }]));
    let mut view = harness(document.clone(), [280., 160.]);
    view.paint();
    view.event(&key("Enter", Modifiers::empty()));
    assert_eq!(document.text().paragraph(0).unwrap().style.indent, 0);
    assert_eq!(
        document.text().paragraph(0).unwrap().style.list,
        ListKind::Tasks
    );
    view.event(&key("Backspace", Modifiers::empty()));
    let text = document.text();
    assert_eq!(text.paragraph_count(), 1);
    assert_eq!(text.paragraph(0).unwrap().style.list, ListKind::None);
    assert!(!text.paragraph(0).unwrap().style.checked);
}

#[test]
fn a_click_opens_a_link_but_dragging_or_clicking_after_the_text_does_not() {
    use plico_renderer::{Point, PointerButton, PointerPhase, platform::EffectPayload};

    let document = Document::new(Text::from_paragraphs([Paragraph {
        runs: vec![Run::new(
            "Guide",
            Attributes {
                link: "guide".into(),
                ..Attributes::default()
            },
        )],
        ..Paragraph::default()
    }]));
    let mut view = harness(document.clone(), [320., 120.]);
    let urls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let received = urls.clone();
    view.widget_mut()
        .on_link(move |url| received.borrow_mut().push(url.to_owned()));

    document.set_selection(0, 0);
    view.paint();
    let [x, y0, _, y1] = view.widget().ime_cursor_area().unwrap();
    let event = |phase, x| {
        UiEvent::mouse(
            phase,
            Point {
                x,
                y: f64::from((y0 + y1) / 2.),
            },
            Some(PointerButton::Primary),
            if phase == PointerPhase::Up { 0 } else { 1 },
            Modifiers::empty(),
        )
    };
    let x = f64::from(x) + 2.;
    view.event(&event(PointerPhase::Down, x));
    view.event(&event(PointerPhase::Up, x));
    assert_eq!(&*urls.borrow(), &["guide"]);

    view.event(&event(PointerPhase::Down, x));
    view.event(&event(PointerPhase::Move, x + 20.));
    view.event(&event(PointerPhase::Up, x + 20.));
    view.event(&event(PointerPhase::Down, x + 110.));
    view.event(&event(PointerPhase::Up, x + 110.));
    assert_eq!(urls.borrow().len(), 1);

    for (url, should_open) in [
        ("https://example.com/guide", true),
        ("javascript:alert(1)", false),
    ] {
        let document = Document::new(Text::from_paragraphs([Paragraph {
            runs: vec![Run::new(
                "Guide",
                Attributes {
                    link: url.into(),
                    ..Attributes::default()
                },
            )],
            ..Paragraph::default()
        }]));
        document.set_selection(0, 0);
        let mut view = harness(document, [320., 120.]);
        view.paint();
        view.event(&event(PointerPhase::Down, x));
        view.event(&event(PointerPhase::Up, x));
        let expected = should_open.then(|| EffectPayload::OpenUrl { url: url.into() });
        assert_eq!(
            view.widget_mut()
                .take_effect()
                .map(|request| request.payload),
            expected
        );
    }
}

#[test]
fn markdown_shortcuts_convert_only_typing_and_restore_markers_on_undo() {
    let doc = Document::default();
    let mut view = harness(doc.clone(), [320., 160.]);
    for character in "## ".chars() {
        view.event(&UiEvent::TextInput(character.to_string()));
    }
    assert!(doc.text().is_empty());
    assert_eq!(doc.text().paragraph(0).unwrap().style.heading, 2);
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "## ");
    assert!(doc.redo());

    for character in "**中文** ".chars() {
        view.event(&UiEvent::TextInput(character.to_string()));
    }
    assert_eq!(doc.text().to_string(), "中文 ");
    assert!(doc.text().attributes_at(0).bold());
    assert!(!doc.text().attributes_at(2).bold());

    doc.set_text(Text::new("```rs"));
    view.event(&key("Enter", Modifiers::empty()));
    assert!(doc.text().paragraph(0).unwrap().style.code_block);
    assert!(doc.text().is_empty());
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "```rs");

    doc.set_text(Text::default());
    view.event(&UiEvent::Paste("**paste**".into()));
    assert_eq!(doc.text().to_string(), "**paste**");
    doc.set_text(Text::default());
    view.widget_mut().set_markdown_shortcuts(false);
    view.event(&UiEvent::TextInput("#".into()));
    view.event(&UiEvent::TextInput(" ".into()));
    assert_eq!(doc.text().to_string(), "# ");
}
