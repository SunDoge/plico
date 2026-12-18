#[path = "richtext_view/ime_geometry.rs"]
mod ime_geometry;
#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
use plico::{KeyEvent, KeyPhase, Modifiers, Theme};
use plico_editor::richtext::{
    Attachment, Attributes, Document, InlineFormat, ListKind, Paragraph, ParagraphStyle,
    RichTextEditor, Run, Text,
};
use plico_renderer::{
    FrameSource, ImeEvent, PaintCommand, Scene, SemanticAction, SemanticRole, TextContext, UiEvent,
    Widget, WidgetGeometry, WidgetHarness, WidgetRasterImage,
};
use plico_tree::{
    TreeSource, TreeView, Ui,
    widgets::{button_base, column, hosted},
};
use std::{cell::RefCell, rc::Rc};

fn key(key: &str, modifiers: Modifiers) -> UiEvent {
    UiEvent::Key(KeyEvent::logical(KeyPhase::Down, key, modifiers))
}

fn harness(document: Document, size: [f32; 2]) -> WidgetHarness<RichTextEditor> {
    let mut harness = WidgetHarness::new(RichTextEditor::new(document));
    harness.layout(WidgetGeometry {
        content_size: size,
        ..WidgetGeometry::default()
    });
    harness.widget_mut().focus_changed(true);
    harness
}

#[test]
fn read_only_editor_preserves_selection_clipboard_and_links_without_editing() {
    use plico_renderer::{Point, PointerButton, PointerPhase, platform::EffectPayload};

    let text = Text::from_html("<p><a href=\"https://example.com\">Guide</a></p>");
    let document = Document::new(text);
    let mut view = harness(document.clone(), [320., 120.]);
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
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

    for phase in [PointerPhase::Down, PointerPhase::Up] {
        view.event(&pointer_events::event(
            phase,
            Point {
                x: f64::from(x) + 2.,
                y: f64::from((y0 + y1) / 2.),
            },
            Some(PointerButton::Primary),
            u32::from(phase == PointerPhase::Down),
            Modifiers::empty(),
        ));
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
    use plico_renderer::platform::{ClipboardContent, EffectCompletion, EffectResult};

    let document = Document::new(Text::new("Original"));
    let mut view = harness(document.clone(), [320., 120.]);
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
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
    view.widget_mut().complete_effect(EffectCompletion {
        id: paste.id,
        op: paste.payload.op(),
        result: EffectResult::ClipboardContent(ClipboardContent {
            text: Some("stale".into()),
            ..ClipboardContent::default()
        }),
    });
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
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };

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
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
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
fn virtual_layout_follows_a_far_caret_without_shaping_the_document() {
    let document = Document::new(Text::from_paragraphs((0..50_000).map(|i| Paragraph {
        runs: vec![Run::new(format!("Line {i} — 文"), Attributes::default())],
        ..Paragraph::default()
    })));
    let mut harness = harness(document.clone(), [280., 140.]);
    let last = harness.paint().flattened();
    let visible = harness.widget().visible_paragraphs();
    assert_eq!(visible.end, 50_000);
    assert!(visible.len() < 20);
    assert!(last.commands.len() < 180);
    assert!(harness.widget().ime_state().unwrap().surrounding_text.len() < 4_000);

    document.set_selection(0, 0);
    harness.paint();
    let visible = harness.widget().visible_paragraphs();
    assert_eq!(visible.start, 0);
    assert!(visible.end < 20);
    let first = harness.widget().ime_state().unwrap().cursor_area;
    assert!(first[1] >= 0. && first[3] <= 140.);
}

#[test]
fn inline_images_and_typography_reach_the_scene() {
    let document = Document::new(Text::from_paragraphs([
        Paragraph {
            style: ParagraphStyle {
                heading: 1,
                ..ParagraphStyle::default()
            },
            runs: vec![Run::new("Heading", Attributes::default())],
            ..Paragraph::default()
        },
        Paragraph {
            style: ParagraphStyle {
                list: ListKind::Tasks,
                checked: true,
                ..ParagraphStyle::default()
            },
            runs: vec![Run::new(
                "Inline code",
                Attributes {
                    code: true,
                    ..Attributes::default()
                },
            )],
            ..Paragraph::default()
        },
    ]));
    document.insert_attachment(Attachment {
        image: None,
        width: 25.,
        height: 16.,
        name: "Local image".into(),
        url: "preview".into(),
    });
    let mut harness = harness(document, [400., 200.]);
    harness.widget_mut().set_theme(Theme::dark());
    harness.widget_mut().set_attachment_image(
        "preview",
        WidgetRasterImage::from_rgba8(2, 2, vec![255; 16]).unwrap(),
    );
    let scene = harness.paint().flattened();
    assert!(scene.commands.iter().any(
        |command| matches!(command, PaintCommand::GlyphRun { font_size, .. } if *font_size > 20.)
    ));
    assert!(scene.commands.iter().any(|command| matches!(
        command,
        PaintCommand::Fill {
            brush: peniko::Brush::Image(_),
            ..
        }
    )));
    assert!(
        scene
            .commands
            .iter()
            .any(|command| matches!(command, PaintCommand::Stroke { .. }))
    );
}

#[test]
fn wrapped_paragraph_paints_only_the_visible_inline_images() {
    let document = Document::new(Text::new("wrapped text ".repeat(400)));
    let attachment = Attachment {
        image: Some(std::sync::Arc::new(
            WidgetRasterImage::from_rgba8(2, 2, vec![255; 16]).unwrap(),
        )),
        width: 35.,
        height: 20.,
        name: String::new(),
        url: String::new(),
    };
    let end = document.text().len();
    document.set_selection(end, end);
    document.insert_attachment(Attachment {
        image: Some(std::sync::Arc::new(
            WidgetRasterImage::from_rgba8(3, 2, vec![255; 24]).unwrap(),
        )),
        ..attachment.clone()
    });
    // Force the indexed attachment path, with unloaded objects between the
    // first and last loaded ones.
    for index in (400..4000).step_by(50).rev() {
        document.set_selection(index, index);
        document.insert_attachment(Attachment {
            image: None,
            ..attachment.clone()
        });
    }
    document.set_selection(0, 0);
    document.insert_attachment(attachment);
    document.set_selection(0, 0);
    let mut view = harness(document.clone(), [220., 90.]);
    let image_widths = |scene: Scene| {
        scene
            .flattened()
            .commands
            .iter()
            .filter_map(|command| match command {
                PaintCommand::Fill {
                    brush: peniko::Brush::Image(image),
                    ..
                } => Some(image.image.width),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(image_widths(view.paint()), [2]);
    assert!(view.event(&key("End", Modifiers::CONTROL)).is_handled());
    assert_eq!(image_widths(view.paint()), [3]);
}

#[test]
fn whole_paragraph_selection_only_paints_visible_rows() {
    use plico_renderer::{GesturePhase, Point, WheelDeltaMode, WheelEvent};

    let document = Document::new(Text::new("Plico עברית e\u{301} ".repeat(500)));
    document.set_selection(0, document.text().len());
    let mut view = harness(document, [240., 100.]);
    let _ = view.paint();
    for delta_y in [-100_000., 800., 2500.] {
        view.event(&UiEvent::Wheel(WheelEvent {
            position: Point { x: 40., y: 40. },
            delta_x: 0.,
            delta_y,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        }));
        let fills = view
            .paint()
            .commands
            .iter()
            .filter(|command| matches!(command, PaintCommand::Fill { .. }))
            .count();
        assert!(
            (3..=12).contains(&fills),
            "{fills} fills at scroll delta {delta_y}"
        );
    }
}

struct Host {
    editor: Rc<RefCell<RichTextEditor>>,
    revision: u64,
}

impl TreeView for Host {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().show(ui, |ui| {
            button_base("Format")
                .width(84.)
                .height(32.)
                .keep_pointer_focus()
                .show(ui);
            hosted(&self.editor)
                .aria_label("Note")
                .width(360.)
                .height(160.)
                .revision(self.revision)
                .show(ui);
            button_base("After").width(84.).height(32.).show(ui);
        });
    }
}

fn host(editor: RichTextEditor) -> TreeSource<Host> {
    TreeSource::new(Host {
        editor: Rc::new(RefCell::new(editor)),
        revision: 0,
    })
}

#[test]
fn hosted_read_only_editor_keeps_focusable_multiline_semantics_and_tab_order() {
    let document = Document::new(Text::from_markdown("- [ ] Test\n- [x] Done"));
    let mut editor = RichTextEditor::new(document.clone());
    editor.set_read_only(true);
    let mut host = host(editor);
    host.set_semantics_enabled(true);
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let size = (400, 260);
    host.render_frame(&mut scene, &mut text, size, 1.).unwrap();
    let snapshot = host.semantic_snapshot().unwrap();
    let note = snapshot
        .node_by_role(SemanticRole::TextInput, "Note", None)
        .unwrap();
    assert!(note.states.multiline && note.states.read_only);
    assert!(!note.disabled);
    assert!(host.handle_semantic_action(SemanticAction::Focus { target: note.id }));
    assert_eq!(host.semantics().focus, Some(note.id));
    assert!(host.ime_state().is_none());
    assert_eq!(
        host.handle_event(key("Tab", Modifiers::empty())).text_input,
        Some(false)
    );
    host.render_frame(&mut scene, &mut text, size, 1.).unwrap();
    let snapshot = host.semantic_snapshot().unwrap();
    let after = snapshot
        .node_by_role(SemanticRole::Button, "After", None)
        .unwrap();
    assert_eq!(snapshot.focus, Some(after.id));
    assert_eq!(document.text().paragraph(0).unwrap().style.indent, 0);
}

#[test]
fn hosted_editor_focus_routes_key_and_exposes_current_value() {
    let document = Document::new(Text::new("selected"));
    document.set_selection(0, 8);
    let mut host = host(RichTextEditor::new(document.clone()));
    host.set_semantics_enabled(true);
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let size = (400, 200);
    host.render_frame(&mut scene, &mut text, size, 1.).unwrap();
    let note = host
        .semantic_snapshot()
        .unwrap()
        .node_by_role(SemanticRole::TextInput, "Note", None)
        .unwrap()
        .clone();
    assert!(host.handle_semantic_action(SemanticAction::Focus { target: note.id }));
    let format = host
        .semantics()
        .node_by_role(SemanticRole::Button, "Format", None)
        .unwrap()
        .bounds;
    for phase in [
        plico_renderer::PointerPhase::Down,
        plico_renderer::PointerPhase::Up,
    ] {
        let response = host.handle_event(UiEvent::Pointer(plico_renderer::PointerEvent {
            phase,
            position: plico_renderer::Point {
                x: f64::from((format[0] + format[2]) * 0.5),
                y: f64::from((format[1] + format[3]) * 0.5),
            },
            button: Some(plico_renderer::PointerButton::Primary),
            buttons: if phase == plico_renderer::PointerPhase::Down {
                1
            } else {
                0
            },
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }));
        assert_eq!(response.text_input, Some(true));
    }
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    assert!(host.handle_event(key("b", primary)).handled);
    assert_eq!(
        document.formatting().inline(InlineFormat::Bold),
        plico_editor::richtext::FormatState::On
    );
    assert!(host.handle_event(UiEvent::TextInput("编辑".into())).handled);
    host.render_frame(&mut scene, &mut text, size, 1.).unwrap();
    let snapshot = host.semantic_snapshot().unwrap();
    assert_eq!(snapshot.focus, Some(note.id));
    assert_eq!(
        snapshot
            .node_by_role(SemanticRole::TextInput, "Note", None)
            .unwrap()
            .value
            .as_deref(),
        Some("编辑")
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
        pointer_events::event(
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
fn tab_follows_window_order_and_list_indentation_stays_in_the_editor() {
    let document = Document::new(Text::new("Note"));
    let mut host = host(RichTextEditor::new(document.clone()));
    host.set_semantics_enabled(true);
    let mut tcx = TextContext::new();
    let size = (400, 260);
    let mut scene = Scene::new();
    host.render_frame(&mut scene, &mut tcx, size, 1.).unwrap();
    for (label, modifiers, ime) in [
        ("Format", Modifiers::empty(), false),
        ("Note", Modifiers::empty(), true),
        ("After", Modifiers::empty(), false),
        ("Note", Modifiers::SHIFT, true),
    ] {
        let response = host.handle_event(key("Tab", modifiers));
        assert!(response.handled);
        assert_eq!(response.text_input, Some(ime));
        host.render_frame(&mut scene, &mut tcx, size, 1.).unwrap();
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

#[test]
fn hosted_rich_clipboard_dispatch_preserves_html_and_rejects_stale_paste() {
    use plico_renderer::platform::{
        ClipboardContent, EffectCompletion, EffectPayload, EffectResult,
    };

    let doc = Document::new(Text::new("alpha").format(0..5, |a| a.weight = 700));
    doc.set_selection(0, 5);
    let mut host = host(RichTextEditor::new(doc.clone()));
    host.set_semantics_enabled(true);
    let mut scene = Scene::new();
    let mut tcx = TextContext::new();
    host.render_frame(&mut scene, &mut tcx, (400, 260), 1.)
        .unwrap();
    let note = host
        .semantic_snapshot()
        .unwrap()
        .node_by_role(SemanticRole::TextInput, "Note", None)
        .unwrap()
        .id;
    assert!(host.handle_semantic_action(SemanticAction::Focus { target: note }));
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    assert!(host.handle_event(key("c", primary)).handled);
    let request = host.take_effect().unwrap();
    let EffectPayload::ClipboardWriteContent(content) = request.payload else {
        panic!("expected a clipboard write")
    };
    assert_eq!(content.text.as_deref(), Some("alpha"));
    assert!(content.html.unwrap().contains("<strong>"));
    assert_eq!(content.formats["text/markdown"], b"**alpha**");

    let complete_paste = |host: &mut TreeSource<Host>, modifiers, stale| {
        assert!(host.handle_event(key("v", modifiers)).handled);
        let request = host.take_effect().unwrap();
        if modifiers.contains(Modifiers::SHIFT) {
            assert_eq!(request.payload, EffectPayload::ClipboardReadContent);
        } else {
            assert_eq!(
                request.payload,
                EffectPayload::ClipboardReadFormats {
                    formats: vec![
                        "application/x-plico-rich-text".into(),
                        "text/rtf".into(),
                        "text/markdown".into(),
                        "application/x-plico-rich-text-local-copy".into()
                    ],
                }
            );
        }
        if stale {
            doc.set_selection(0, 0);
        }
        host.complete_effect(EffectCompletion {
            id: request.id,
            op: request.payload.op(),
            result: EffectResult::ClipboardContent(ClipboardContent {
                html: Some("<p><em>乙</em></p>".into()),
                text: Some("乙".into()),
                ..ClipboardContent::default()
            }),
        });
    };

    complete_paste(&mut host, primary, true);
    assert_eq!(doc.text().to_string(), "alpha");
    doc.set_selection(0, 5);
    complete_paste(&mut host, primary, false);
    assert_eq!(doc.text().to_string(), "乙");
    assert!(doc.text().attributes_at(0).italic);
    assert!(doc.undo());
    doc.set_selection(0, 5);
    complete_paste(&mut host, primary | Modifiers::SHIFT, false);
    assert_eq!(doc.text().to_string(), "乙");
    assert!(doc.text().attributes_at(0).bold());
    assert!(!doc.text().attributes_at(0).italic);
}

#[test]
fn image_only_clipboard_paste_mounts_a_local_attachment() {
    use plico_renderer::platform::{
        ClipboardContent, ClipboardImage, EffectCompletion, EffectResult,
    };

    let doc = Document::default();
    let mut view = harness(doc.clone(), [320., 120.]);
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    view.event(&key("v", primary));
    let request = view.widget_mut().take_effect().unwrap();
    view.widget_mut().complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ClipboardContent(ClipboardContent {
            image: Some(ClipboardImage {
                width: 4,
                height: 4,
                rgba: vec![255; 64],
            }),
            ..ClipboardContent::default()
        }),
    });
    assert_eq!(doc.text().len(), 1);
    assert_eq!(doc.text().plain_text(), "Clipboard image");
    let scene = view.paint().flattened();
    assert!(scene.commands.iter().any(|command| matches!(
        command,
        PaintCommand::Fill {
            brush: peniko::Brush::Image(_),
            ..
        }
    )));
}

#[test]
fn native_rtf_and_markdown_clipboard_formats_have_ordered_fallbacks() {
    use plico_renderer::platform::{ClipboardContent, EffectCompletion, EffectResult};
    use std::collections::BTreeMap;

    let mut paragraph = Paragraph {
        runs: vec![Run::new(
            "rich",
            Attributes {
                tag: "citation".into(),
                weight: 650,
                link: "javascript:alert(1)".into(),
                ..Attributes::default()
            },
        )],
        ..Paragraph::default()
    };
    paragraph.style.id = "from-source".into();
    let private = serde_json::to_vec(&[paragraph]).unwrap();
    let rich = "application/x-plico-rich-text";
    let rtf = "text/rtf";
    let markdown = "text/markdown";
    let styled_rtf = br"{\rtf1\ansi\b rtf}".to_vec();
    let doc = Document::default();
    let mut view = harness(doc.clone(), [320., 120.]);
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };

    for (formats, html, plain, expected, modifiers) in [
        (
            BTreeMap::from([
                (rich, private),
                (rtf, styled_rtf.clone()),
                (markdown, b"**md**".to_vec()),
            ]),
            Some("<i>html</i>"),
            "plain",
            "rich",
            primary,
        ),
        (
            BTreeMap::from([
                (rich, b"invalid".to_vec()),
                (rtf, styled_rtf.clone()),
                (markdown, b"**md**".to_vec()),
            ]),
            Some("<i>html</i>"),
            "plain",
            "html",
            primary,
        ),
        (
            BTreeMap::from([(rtf, styled_rtf.clone()), (markdown, b"**md**".to_vec())]),
            Some("<p></p>"),
            "plain",
            "rtf",
            primary,
        ),
        (
            BTreeMap::from([
                (rtf, br"{\rtf1\b truncated".to_vec()),
                (markdown, b"**md**".to_vec()),
            ]),
            Some("<p></p>"),
            "plain",
            "md",
            primary,
        ),
        (
            BTreeMap::from([(markdown, vec![0xff])]),
            None,
            "plain",
            "plain",
            primary,
        ),
        (
            BTreeMap::from([(rtf, styled_rtf), (markdown, b"**md**".to_vec())]),
            Some("<i>html</i>"),
            "plain",
            "plain",
            primary | Modifiers::SHIFT,
        ),
    ] {
        doc.set_text(Text::default());
        view.event(&key("v", modifiers));
        let request = view.widget_mut().take_effect().unwrap();
        view.widget_mut().complete_effect(EffectCompletion {
            id: request.id,
            op: request.payload.op(),
            result: EffectResult::ClipboardContent(ClipboardContent {
                html: html.map(str::to_owned),
                text: Some(plain.into()),
                formats: formats
                    .into_iter()
                    .map(|(mime, data)| (mime.to_owned(), data))
                    .collect(),
                ..ClipboardContent::default()
            }),
        });
        let text = doc.text();
        assert_eq!(text.to_string(), expected);
        assert!(text.paragraph(0).unwrap().style.id.is_empty());
        let attr = text.attributes_at(0);
        assert_eq!(attr.italic, expected == "html");
        assert_eq!(attr.bold(), matches!(expected, "rich" | "rtf" | "md"));
        if expected == "rich" {
            assert_eq!(attr.tag, "citation");
            assert_eq!(attr.weight, 650);
            assert!(attr.link.is_empty());
        }
    }
}

fn selection_pointer(
    position: plico_renderer::Point,
    phase: plico_renderer::PointerPhase,
) -> UiEvent {
    use plico_renderer::{PointerButton, PointerPhase};
    pointer_events::event(
        phase,
        position,
        matches!(phase, PointerPhase::Down | PointerPhase::Up).then_some(PointerButton::Primary),
        u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
        Modifiers::empty(),
    )
}

#[test]
fn hosted_rich_text_menu_routes_to_its_window_and_applies_current_edit_commands() {
    use plico_renderer::{
        Point, PointerButton, PointerPhase, WindowMetrics,
        platform::{
            ClipboardContent, ContextMenuItem, EffectCompletion, EffectPayload, EffectResult,
            EffectScope, MenuPosition, effect::MenuKeyboardFocus, initial_window_resource_key,
        },
    };

    let document = Document::new(Text::new("alpha beta").format(0..5, |a| a.weight = 700));
    let mut host = host(RichTextEditor::new(document.clone()));
    let owner = initial_window_resource_key(2);
    host.handle_event(UiEvent::WindowMetrics(WindowMetrics {
        window_key: owner,
        ..Default::default()
    }));
    host.set_semantics_enabled(true);
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    host.render_frame(&mut scene, &mut text, (400, 260), 1.)
        .unwrap();
    let target = host
        .semantic_snapshot()
        .unwrap()
        .node_by_role(SemanticRole::TextInput, "Note", None)
        .unwrap()
        .id;
    assert!(host.handle_semantic_action(SemanticAction::Focus { target }));
    let mut caret_position = |host: &mut TreeSource<Host>, offset| {
        document.set_selection(offset, offset);
        host.update(|view| view.revision += 1);
        host.render_frame(&mut scene, &mut text, (400, 260), 1.)
            .unwrap();
        let [x, y, _, bottom] = host.ime_state().unwrap().cursor_area;
        Point {
            x,
            y: (y + bottom) * 0.5,
        }
    };
    let inside = caret_position(&mut host, 2);
    let outside = caret_position(&mut host, 8);
    let click = |point| {
        pointer_events::event(
            PointerPhase::Down,
            point,
            Some(PointerButton::Secondary),
            2,
            Modifiers::empty(),
        )
    };
    let enabled = |items: &[ContextMenuItem], command: &str| {
        items.iter().find_map(|item| match item {
            ContextMenuItem::Item { id, enabled, .. } if id == command => Some(*enabled),
            _ => None,
        })
    };
    document.set_selection(5, 0);
    assert!(host.handle_event(click(inside)).handled);
    let request = host.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected context menu")
    };
    assert_eq!(menu.window_id, owner);
    assert_eq!(request.scope, EffectScope::Window(owner));
    assert_eq!(
        menu.position,
        Some(MenuPosition {
            x: inside.x.round() as i32,
            y: inside.y.round() as i32
        })
    );
    assert_eq!(menu.keyboard_focus, None);
    assert_eq!(document.selection(), [5, 0]);
    assert_eq!(enabled(&menu.items, "cut"), Some(true));
    host.handle_event(UiEvent::Focus(false));
    host.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("cut".into())),
    });
    assert_eq!(document.text().to_string(), " beta");
    let EffectPayload::ClipboardWriteContent(clipboard) = host.take_effect().unwrap().payload
    else {
        panic!("expected cut to retain rich clipboard formats");
    };
    assert_eq!(clipboard.formats["text/markdown"], b"**alpha**");
    assert!(document.undo());
    host.handle_event(UiEvent::Focus(true));
    assert!(host.handle_event(click(outside)).handled);
    assert_eq!(document.selection(), [8, 8]);
    let request = host.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected context menu")
    };
    assert_eq!(enabled(&menu.items, "copy"), Some(false));
    host.handle_event(UiEvent::Focus(false));
    host.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("paste".into())),
    });
    let request = host.take_effect().unwrap();
    assert!(matches!(
        request.payload,
        EffectPayload::ClipboardReadFormats { .. }
    ));
    host.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ClipboardContent(ClipboardContent {
            text: Some("!".into()),
            ..Default::default()
        }),
    });
    assert_eq!(document.text().to_string(), "alpha be!ta");

    host.handle_event(UiEvent::Focus(true));
    host.view().editor.borrow_mut().set_read_only(true);
    assert!(host.handle_event(key("F10", Modifiers::SHIFT)).handled);
    let request = host.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected context menu")
    };
    assert_eq!(menu.keyboard_focus, Some(MenuKeyboardFocus::First));
    assert_eq!(enabled(&menu.items, "cut"), None);
    assert_eq!(enabled(&menu.items, "paste"), None);
    assert_eq!(enabled(&menu.items, "selectAll"), Some(true));
    document.set_selection(1, 1);
    host.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("selectAll".into())),
    });
    assert_eq!(document.selection(), [1, 1]);
}

#[test]
fn hosted_edit_menu_follows_the_slot_catalog_when_the_language_changes() {
    use plico::{CalendarDate, Direction, Localizer};
    use plico_renderer::platform::{
        ContextMenuItem, EffectCompletion, EffectPayload, EffectResult,
    };
    use std::borrow::Cow;

    struct Catalog;
    impl Localizer for Catalog {
        fn locale(&self) -> &str {
            "ar"
        }
        fn text(&self, id: &str, fallback: &'static str) -> Cow<'_, str> {
            Cow::Borrowed(match id {
                "selection-copy" => "نسخ",
                "selection-select-all" => "تحديد الكل",
                _ => fallback,
            })
        }
        fn month_year(&self, date: CalendarDate) -> String {
            date.to_string()
        }
        fn weekday(&self, _: usize) -> Cow<'_, str> {
            Cow::Borrowed("")
        }
    }

    struct LocalizedHost {
        localized: bool,
        editor: Rc<RefCell<RichTextEditor>>,
    }

    impl TreeView for LocalizedHost {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let show_editor = |ui: &mut Ui<'_>| {
                hosted(&self.editor)
                    .aria_label("Note")
                    .width(360.)
                    .height(160.)
                    .show(ui);
            };
            if self.localized {
                ui.provide(Rc::new(Catalog) as Rc<dyn Localizer>, |ui| {
                    ui.provide(Direction::Rtl, show_editor);
                });
            } else {
                show_editor(ui);
            }
        }
    }

    let document = Document::new(Text::new("Alpha"));
    document.set_selection(0, 5);
    let mut host = TreeSource::new(LocalizedHost {
        localized: false,
        editor: Rc::new(RefCell::new(RichTextEditor::new(document))),
    });
    host.set_semantics_enabled(true);
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    for (localized, copy, select_all) in [
        (false, "Copy", "Select All"),
        (true, "نسخ", "تحديد الكل"),
        (false, "Copy", "Select All"),
    ] {
        host.update(|view| view.localized = localized);
        host.render_frame(&mut scene, &mut text, (400, 260), 1.)
            .unwrap();
        let target = host
            .semantic_snapshot()
            .unwrap()
            .node_by_role(SemanticRole::TextInput, "Note", None)
            .unwrap()
            .id;
        assert!(host.handle_semantic_action(SemanticAction::Focus { target }));
        assert!(
            host.handle_event(key("ContextMenu", Modifiers::empty()))
                .handled
        );
        let request = host.take_effect().unwrap();
        let EffectPayload::ContextMenuShow(menu) = &request.payload else {
            panic!("expected an edit menu");
        };
        assert_eq!(menu.right_to_left, localized);
        let label = |command: &str| {
            menu.items.iter().find_map(|item| match item {
                ContextMenuItem::Item { id, label, .. } if id == command => Some(label.as_str()),
                _ => None,
            })
        };
        assert_eq!(label("copy"), Some(copy));
        assert_eq!(label("selectAll"), Some(select_all));
        assert_eq!(label("paste"), Some("Paste"));
        host.complete_effect(EffectCompletion {
            id: request.id,
            op: request.payload.op(),
            result: EffectResult::ContextMenuSelection(Some("copy".into())),
        });
        let EffectPayload::ClipboardWriteContent(content) = host.take_effect().unwrap().payload
        else {
            panic!("expected the localized Copy item to write to the clipboard");
        };
        assert_eq!(content.text.as_deref(), Some("Alpha"));
    }
}

#[test]
fn rich_text_clicks_and_drags_select_whole_words_and_paragraphs() {
    use plico_renderer::{Point, PointerPhase};
    use std::time::Duration;

    let document = Document::new(Text::new("alpha beta gamma\nsecond text here\nlast"));
    let mut view = harness(document.clone(), [320., 150.]);
    let mut position = |offset| {
        document.set_selection(offset, offset);
        view.paint();
        let [x, top, _, bottom] = view.widget().ime_cursor_area().unwrap();
        Point {
            x: f64::from(x),
            y: f64::from((top + bottom) * 0.5),
        }
    };
    let (alpha, beta, gamma, second) = (position(2), position(8), position(14), position(22));
    let send = |view: &mut WidgetHarness<RichTextEditor>, point, phase| {
        view.event(&selection_pointer(point, phase));
    };
    let time = |view: &mut WidgetHarness<RichTextEditor>, milliseconds| {
        view.widget_mut().set_frame_time(plico::FrameTime {
            now: Duration::from_millis(milliseconds),
            ..Default::default()
        });
    };

    send(&mut view, beta, PointerPhase::Down);
    send(&mut view, beta, PointerPhase::Up);
    time(&mut view, 100);
    send(&mut view, beta, PointerPhase::Down);
    assert_eq!(document.selection(), [6, 10]);
    send(&mut view, gamma, PointerPhase::Move);
    assert_eq!(document.selection(), [6, 16]);
    send(&mut view, alpha, PointerPhase::Move);
    assert_eq!(document.selection(), [10, 0]);
    send(&mut view, alpha, PointerPhase::Up);

    for milliseconds in [120, 240, 360] {
        time(&mut view, milliseconds);
        send(&mut view, second, PointerPhase::Down);
        if milliseconds != 360 {
            send(&mut view, second, PointerPhase::Up);
        }
    }
    assert_eq!(document.selection(), [17, 34]);
    send(&mut view, alpha, PointerPhase::Move);
    assert_eq!(document.selection(), [34, 0]);
    send(&mut view, alpha, PointerPhase::Up);

    document.set_text(Text::new("カタカナ"));
    document.set_selection(1, 1);
    view.paint();
    let [x, top, _, bottom] = view.widget().ime_cursor_area().unwrap();
    let kana = Point {
        x: f64::from(x),
        y: f64::from((top + bottom) * 0.5),
    };
    time(&mut view, 1_000);
    send(&mut view, kana, PointerPhase::Down);
    send(&mut view, kana, PointerPhase::Up);
    time(&mut view, 1_100);
    send(&mut view, kana, PointerPhase::Down);
    assert_eq!(document.selection(), [1, 2]);
}

#[test]
fn hosted_rich_text_uses_event_time_without_requiring_a_new_frame() {
    use plico_renderer::{MultiClickSettings, Point, PointerPhase};
    use std::time::Duration;

    let document = Document::new(Text::new("alpha beta"));
    document.set_selection(8, 8);
    let clock = plico::VirtualClock::default();
    let mut host = TreeSource::with_clock(
        Host {
            editor: Rc::new(RefCell::new(RichTextEditor::new(document.clone()))),
            revision: 0,
        },
        clock.clone(),
    );
    host.set_semantics_enabled(true);
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    host.render_frame(&mut scene, &mut text, (400, 250), 1.)
        .unwrap();
    let snapshot = host.semantic_snapshot().unwrap();
    let note = snapshot
        .node_by_role(SemanticRole::TextInput, "Note", None)
        .unwrap();
    assert!(host.handle_semantic_action(SemanticAction::Focus { target: note.id }));
    host.render_frame(&mut scene, &mut text, (400, 250), 1.)
        .unwrap();
    let [x, top, _, bottom] = host.ime_state().unwrap().cursor_area;
    let point = Point {
        x,
        y: (top + bottom) * 0.5,
    };
    let click = |host: &mut TreeSource<Host>, point| {
        host.handle_event(selection_pointer(point, PointerPhase::Down));
        host.handle_event(selection_pointer(point, PointerPhase::Up));
    };

    click(&mut host, point);
    clock.advance(Duration::from_millis(750)).unwrap();
    click(&mut host, point);
    assert_eq!(document.selection()[0], document.selection()[1]);

    host.set_multi_click_settings(MultiClickSettings {
        interval: Duration::from_secs(1),
        ..Default::default()
    });
    click(&mut host, point);
    clock.advance(Duration::from_millis(750)).unwrap();
    click(&mut host, point);
    assert_eq!(document.selection(), [6, 10]);

    host.set_multi_click_settings(MultiClickSettings {
        interval: Duration::from_secs(1),
        distance: 0.5,
    });
    click(&mut host, point);
    clock.advance(Duration::from_millis(100)).unwrap();
    click(
        &mut host,
        Point {
            x: point.x + 1.,
            ..point
        },
    );
    assert_eq!(document.selection()[0], document.selection()[1]);
}

#[test]
fn dragging_outside_rich_text_scrolls_and_keeps_the_original_anchor() {
    use plico_renderer::{Point, PointerPhase};

    let document = Document::new(Text::new("several words on a line\n".repeat(80)));
    let mut view = harness(document.clone(), [260., 110.]);
    document.set_selection(2, 2);
    view.paint();
    let [x, top, _, bottom] = view.widget().ime_cursor_area().unwrap();
    let inside = Point {
        x: f64::from(x),
        y: f64::from((top + bottom) * 0.5),
    };
    view.event(&selection_pointer(inside, PointerPhase::Down));
    let anchor = document.selection()[0];
    let outside = Point {
        x: inside.x,
        y: 155.,
    };
    view.event(&selection_pointer(outside, PointerPhase::Move));
    let first = document.selection()[1];
    view.paint();
    assert!(view.widget().visible_paragraphs().start > 0);
    view.event(&selection_pointer(outside, PointerPhase::Move));
    assert_eq!(document.selection()[0], anchor);
    assert!(document.selection()[1] > first);
    view.event(&selection_pointer(outside, PointerPhase::Up));
}

#[test]
fn rich_text_vertical_arrows_step_from_selection_edges_and_skip_heading_margins() {
    let document = Document::new(Text::from_markdown("first line\n\n# heading\n\nlast line"));
    let mut view = harness(document.clone(), [280., 140.]);
    let text = document.text();
    let first = text.paragraph_range(2);
    let middle = text.paragraph_range(first.end + 1);
    let last = text.paragraph_range(middle.end + 1);
    document.set_selection(last.start + 3, middle.start + 3);
    view.paint();
    assert!(
        view.event(&key("ArrowDown", Modifiers::empty()))
            .selection_changed()
    );
    assert_eq!(document.selection(), [text.len(); 2]);

    document.set_selection(middle.start + 1, last.start + 2);
    view.paint();
    view.event(&key("ArrowUp", Modifiers::empty()));
    let [anchor, caret] = document.selection();
    assert_eq!(anchor, caret);
    assert!(first.contains(&caret));

    document.set_selection(middle.start + 1, middle.start + 1);
    view.paint();
    view.event(&key("ArrowDown", Modifiers::SHIFT));
    let [anchor, caret] = document.selection();
    assert_eq!(anchor, middle.start + 1);
    assert!(last.contains(&caret));
}

#[test]
fn rich_text_uses_platform_paragraph_and_document_shortcuts() {
    let document = Document::new(Text::new("one two\nthree four\nfive six"));
    let mut view = harness(document.clone(), [280., 140.]);
    let paragraph = if cfg!(target_os = "macos") {
        Modifiers::ALT
    } else {
        Modifiers::CONTROL
    };
    document.set_selection(12, 12);
    view.paint();
    view.event(&key("ArrowUp", paragraph));
    assert_eq!(document.selection(), [8; 2]);
    view.event(&key("ArrowUp", paragraph));
    assert_eq!(document.selection(), [0; 2]);
    view.event(&key("ArrowDown", paragraph | Modifiers::SHIFT));
    assert_eq!(
        document.selection(),
        [0, if cfg!(target_os = "macos") { 7 } else { 8 }]
    );

    view.event(&key("End", Modifiers::CONTROL));
    assert_eq!(document.selection(), [document.text().len(); 2]);
    if cfg!(target_os = "macos") {
        view.event(&key("ArrowUp", Modifiers::META));
    } else {
        view.event(&key("Home", Modifiers::CONTROL));
    }
    assert_eq!(document.selection(), [0; 2]);
}

#[test]
fn hosted_rich_text_pages_beyond_the_viewport_with_exact_column_and_shift_anchor() {
    let row = "abcdefghij abcdefghij\n";
    let document = Document::new(Text::new(row.repeat(400)));
    let start = 7 * row.len() + 5;
    document.set_selection(start, start);
    let mut host = host(RichTextEditor::new(document.clone()));
    host.set_semantics_enabled(true);
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let size = (400, 240);
    host.render_frame(&mut scene, &mut text, size, 1.).unwrap();
    let snapshot = host.semantic_snapshot().unwrap();
    let note = snapshot
        .node_by_role(SemanticRole::TextInput, "Note", None)
        .unwrap();
    assert!(host.handle_semantic_action(SemanticAction::Focus { target: note.id }));
    host.render_frame(&mut scene, &mut text, size, 1.).unwrap();

    let page_down = key("PageDown", Modifiers::SHIFT);
    host.prepare_for_input(&mut text, &page_down).unwrap();
    assert!(host.handle_event(page_down).handled);
    let [anchor, down] = document.selection();
    assert_eq!(anchor, start);
    assert_eq!(down % row.len(), 5);
    assert!(down > start + 4 * row.len());

    let page_up = key("PageUp", Modifiers::SHIFT);
    host.prepare_for_input(&mut text, &page_up).unwrap();
    assert!(host.handle_event(page_up).handled);
    assert_eq!(document.selection(), [start, start]);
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
    host.set_semantics_enabled(true);
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    host.render_frame(&mut scene, &mut text, (400, 260), 1.)
        .unwrap();
    let snapshot = host.semantic_snapshot().unwrap();
    let target = snapshot
        .node_by_role(SemanticRole::TextInput, "Note", None)
        .unwrap()
        .id;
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

#[test]
fn accessible_rich_text_uses_visible_wrapped_lines_and_bidi_geometry() {
    let value = "Hello עולם and more text that wraps. ".repeat(9);
    let document = Document::new(Text::new(value.as_str()));
    let mut view = harness(document, [170., 300.]);
    view.paint();
    let projected = view.widget().accessible_text().unwrap();
    let laid_out = &projected.visible[0].runs;
    assert_eq!(
        laid_out
            .iter()
            .map(|run| run.value.as_str())
            .collect::<String>(),
        value,
    );
    assert!(laid_out.iter().filter(|run| run.ends_line).count() > 1);
    assert!(
        laid_out
            .iter()
            .filter_map(|run| run.geometry.as_ref())
            .any(|geometry| geometry.right_to_left)
    );
    let mut first_row = None;
    let mut last_row = None;
    for run in laid_out.iter() {
        let geometry = run.geometry.as_ref().expect("painted text has geometry");
        assert_eq!(geometry.widths.len(), run.character_lengths.len());
        assert_eq!(geometry.positions.len(), run.character_lengths.len());
        assert!(geometry.positions.windows(2).all(|pair| pair[0] <= pair[1]));
        first_row.get_or_insert(geometry.bounds[1]);
        last_row = Some(geometry.bounds[1]);
    }
    assert!(first_row < last_row);
}

#[test]
fn accessible_inline_objects_preserve_text_positions_and_share_link_activation() {
    use plico_renderer::platform::EffectPayload;

    let document = Document::new(Text::from_html(
        r#"<p>See <a href="https://example.com/setup">Setup <strong>guide</strong></a>.</p>"#,
    ));
    let end = document.text().len();
    document.set_selection(end, end);
    document.insert_attachment(Attachment {
        image: None,
        name: "Diagram".into(),
        url: "local".into(),
        width: 70.,
        height: 25.,
    });
    let mut view = harness(document.clone(), [400., 150.]);
    view.paint();
    let accessible = view.widget().accessible_text().unwrap();
    let links: Vec<_> = accessible
        .runs
        .iter()
        .filter_map(|run| run.link.as_ref())
        .collect();
    assert_eq!(links.len(), 2);
    assert_eq!(links[0], links[1]);
    assert_eq!(links[0].label, "Setup guide");
    let image = accessible
        .visible
        .iter()
        .flat_map(|layout| layout.runs.iter())
        .find(|run| run.attachment.is_some())
        .unwrap();
    assert_eq!(image.attachment.as_ref().unwrap().label, "Diagram");
    assert_eq!(image.value, "\u{fffc}");
    let [x0, y0, x1, y1] = image.geometry.as_ref().unwrap().bounds;
    assert!(((x1 - x0) - 70.).abs() < 0.001);
    assert!(((y1 - y0) - 25.).abs() < 0.001);
    let start = links[0].start;
    assert!(
        view.widget_mut()
            .activate_accessible_text_link(accessible.revision, start)
    );
    assert_eq!(
        view.widget_mut().take_effect().unwrap().payload,
        EffectPayload::OpenUrl {
            url: "https://example.com/setup".into()
        }
    );
    document.set_text(Text::new("new document"));
    assert!(
        !view
            .widget_mut()
            .activate_accessible_text_link(accessible.revision, start)
    );
}

#[test]
fn rich_ime_range_deletion_keeps_the_selection_across_paragraphs() {
    let document = Document::new(Text::new("左\nab😀右"));
    document.set_selection(4, 3);
    let mut editor = harness(document.clone(), [320., 100.]);
    editor.event(&UiEvent::Ime(ImeEvent::DeleteRange {
        offset: 1,
        length: 4,
    }));
    assert_eq!(document.text().to_string(), "左\nab右");
    assert_eq!(document.selection(), [4, 3]);
    assert!(document.undo());
    assert_eq!(document.text().to_string(), "左\nab😀右");
    assert_eq!(document.selection(), [4, 3]);

    editor.event(&UiEvent::Ime(ImeEvent::CommitWithSelection {
        text: "漢".into(),
        selection: plico::ImeCommitSelection {
            anchor: 4,
            caret: -1,
        },
    }));
    assert_eq!(document.text().to_string(), "左\na漢😀右");
    assert_eq!(document.selection(), [5, 2]);
}

#[test]
fn rich_ime_queries_use_absolute_offsets_across_paragraphs_and_bounded_context() {
    let prefix = "左😀\n".repeat(1800);
    let text = Text::new(format!("{prefix}选中右"));
    let start = prefix.chars().count();
    let base = prefix.encode_utf16().count();
    let document = Document::new(text);
    document.set_selection(start, start + 2);
    let mut editor = harness(document.clone(), [320., 100.]);
    editor.paint();
    editor.event(&UiEvent::Ime(ImeEvent::Preedit {
        text: "😀拼".into(),
        cursor: Some((7, 4)),
    }));
    editor.paint();
    let snapshot = editor.widget().ime_state().unwrap();
    assert!(snapshot.surrounding_text.len() < 4000);
    assert_eq!(
        &snapshot.surrounding_text[snapshot.surrounding_cursor..],
        "右"
    );
    assert_eq!(snapshot.selection_utf16, base + 2..base + 3);
    assert!(snapshot.selection_reversed);
    assert_eq!(snapshot.marked_range_utf16, Some(base..base + 3));
    let result = editor.widget().ime_query_text(base + 1..base + 3).unwrap();
    assert_eq!(result.value, "😀拼");
    assert_eq!(result.actual_range, Some(base..base + 3));
    assert_eq!(
        editor.widget().ime_text_for_range(0..4).as_deref(),
        Some("左😀\n")
    );
}
