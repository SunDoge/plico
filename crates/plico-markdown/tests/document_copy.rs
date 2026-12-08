use plico_editor::richtext::{Document, RichTextEditor};
use plico_markdown::{RevealUnit, Stream};
use plico_renderer::{
    ClipboardRequest, FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton,
    PointerEvent, PointerPhase, PointerProperties, UiEvent, Widget, WidgetGeometry, WidgetHarness,
    platform::{EffectCompletion, EffectResult},
};
use plico_tree::{Size, TreeTester, prelude::*};

struct Preview(Stream);

impl TreeView for Preview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.0.show(ui);
    }
}

fn caret(ui: &TreeTester<Preview>, shown: &str, byte: usize) -> Point {
    let rect = ui.text_caret(shown, byte).unwrap();
    Point {
        x: rect.x0 + 0.1,
        y: rect.center().y,
    }
}

fn preview(markdown: &str) -> TreeTester<Preview> {
    let mut stream = Stream::default();
    stream.unit = RevealUnit::AtOnce;
    stream.reduced_motion = true;
    stream.push(markdown);
    TreeTester::with_viewport(Preview(stream), Size::new(400., 280.))
}

fn pointer(phase: PointerPhase, position: Point) -> UiEvent {
    UiEvent::Pointer(PointerEvent {
        phase,
        position,
        button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
        buttons: u32::from(phase != PointerPhase::Up),
        modifiers: Modifiers::empty(),
        properties: PointerProperties::default(),
    })
}

fn key(value: &str, shift: bool) -> UiEvent {
    let mut modifiers = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    modifiers.set(Modifiers::SHIFT, shift);
    UiEvent::Key(KeyEvent::logical(KeyPhase::Down, value, modifiers))
}

#[test]
fn markdown_preview_copies_cross_block_selection_into_rich_text_editor() {
    let mut ui = preview("### Title\n\nFirst **中文** [guide words](/docs), then.");
    let a = caret(&ui, "Title", 0);
    let shown = "First 中文 guide words, then.";
    let b = caret(&ui, shown, shown.find(" words").unwrap());
    // Reversed dragging exercises ordering by visible document position.
    ui.source.handle_event(pointer(PointerPhase::Down, b));
    ui.source.handle_event(pointer(PointerPhase::Move, a));
    ui.source.handle_event(pointer(PointerPhase::Up, a));
    assert_eq!(
        ui.source.selected_text().as_deref(),
        Some("Title\n\nFirst 中文 guide")
    );

    let Some(ClipboardRequest::WriteContent(content)) =
        ui.source.handle_event(key("c", false)).clipboard
    else {
        panic!("expected rich clipboard data from a Markdown selection");
    };
    assert_eq!(content.text.as_deref(), Some("Title\n\nFirst 中文 guide"));
    let expected = "### Title\n\nFirst **中文** [guide](/docs)";
    assert_eq!(content.formats["text/markdown"], expected.as_bytes());

    let document = Document::default();
    let mut editor = WidgetHarness::new(RichTextEditor::new(document.clone()));
    editor.layout(WidgetGeometry {
        content_size: [400., 280.],
        ..Default::default()
    });
    editor.widget_mut().focus_changed(true);
    editor.event(&key("v", false));
    let request = editor.widget_mut().take_effect().unwrap();
    editor.widget_mut().complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ClipboardContent(*content),
    });
    let pasted = document.text();
    assert_eq!(pasted.to_string(), "Title\nFirst 中文 guide");
    assert_eq!(pasted.paragraph(0).unwrap().style.heading, 3);
    assert!(pasted.attributes_at("Title\nFirst ".chars().count()).bold());
    assert_eq!(
        pasted
            .attributes_at("Title\nFirst 中文 ".chars().count())
            .link,
        "/docs"
    );

    let Some(ClipboardRequest::WriteContent(markdown)) =
        ui.source.handle_event(key("c", true)).clipboard
    else {
        panic!("expected Markdown source clipboard data");
    };
    assert_eq!(markdown.text.as_deref(), Some(expected));
    assert!(markdown.html.is_none());
}

#[test]
fn copying_part_of_struck_text_keeps_the_decoration_in_rich_formats() {
    let mut ui = preview("Keep ~~first draft~~ here.");
    let shown = "Keep first draft here.";
    let from = caret(&ui, shown, 11);
    let to = caret(&ui, shown, 16);
    ui.source.handle_event(pointer(PointerPhase::Down, from));
    ui.source.handle_event(pointer(PointerPhase::Move, to));
    ui.source.handle_event(pointer(PointerPhase::Up, to));
    let Some(ClipboardRequest::WriteContent(content)) =
        ui.source.handle_event(key("c", false)).clipboard
    else {
        panic!("expected rich clipboard data from struck text");
    };
    assert_eq!(content.text.as_deref(), Some("draft"));
    assert_eq!(content.formats["text/markdown"], b"~~draft~~");
    assert!(content.html.unwrap().contains("<del>draft</del>"));
}

#[test]
fn copy_as_markdown_from_a_caret_uses_the_whole_visible_source() {
    let markdown = "Title\n\nA **bold** paragraph.\n";
    let mut ui = preview(markdown);
    let point = caret(&ui, "Title", 2);
    ui.source.handle_event(pointer(PointerPhase::Down, point));
    ui.source.handle_event(pointer(PointerPhase::Up, point));
    assert!(ui.source.handle_event(key("c", false)).clipboard.is_none());
    let Some(ClipboardRequest::WriteContent(content)) =
        ui.source.handle_event(key("c", true)).clipboard
    else {
        panic!("expected whole-source clipboard data from a caret");
    };
    assert_eq!(content.text.as_deref(), Some(markdown));
}

fn menu_button(phase: PointerPhase, position: Point) -> UiEvent {
    UiEvent::Pointer(PointerEvent {
        phase,
        position,
        button: Some(PointerButton::Secondary),
        buttons: if phase == PointerPhase::Down { 2 } else { 0 },
        modifiers: Modifiers::empty(),
        properties: PointerProperties::default(),
    })
}

fn right_click(source: &mut TreeSource<Preview>, point: Point) -> plico_renderer::EffectRequest {
    assert!(
        source
            .handle_event(menu_button(PointerPhase::Down, point))
            .handled
    );
    if cfg!(target_os = "windows") {
        assert!(
            source.take_effect().is_none(),
            "Windows opens the popup on release"
        );
        assert!(
            source
                .handle_event(menu_button(PointerPhase::Up, point))
                .handled
        );
    }
    source.take_effect().expect("selection context menu effect")
}

fn choose(
    source: &mut TreeSource<Preview>,
    request: &plico_renderer::EffectRequest,
    command: Option<&str>,
) {
    source.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(command.map(str::to_owned)),
    });
}

#[test]
fn markdown_context_menu_reuses_selection_copy_data_and_native_effects() {
    use plico::ContextMenuItem;
    use plico_renderer::platform::EffectPayload;

    let mut ui = preview("Some **selected text**\n\nA different paragraph");
    let start = caret(&ui, "Some selected text", 5);
    let end = caret(&ui, "Some selected text", 13);
    let inside = caret(&ui, "Some selected text", 8);
    ui.source.handle_event(pointer(PointerPhase::Down, start));
    ui.source.handle_event(pointer(PointerPhase::Move, end));
    ui.source.handle_event(pointer(PointerPhase::Up, end));
    assert_eq!(ui.source.selected_text().as_deref(), Some("selected"));
    let Some(ClipboardRequest::WriteContent(keyboard)) =
        ui.source.handle_event(key("c", false)).clipboard
    else {
        panic!("expected keyboard copy");
    };

    let request = right_click(&mut ui.source, inside);
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected native menu");
    };
    assert_eq!(ui.source.selected_text().as_deref(), Some("selected"));
    let position = menu.position.as_ref().unwrap();
    assert_eq!(
        [position.x, position.y],
        [inside.x.round() as i32, inside.y.round() as i32]
    );
    assert_eq!(menu.keyboard_focus, None);
    assert!(matches!(&menu.items[..], [
        ContextMenuItem::Item { id: copy, enabled: true, .. },
        ContextMenuItem::Separator,
        ContextMenuItem::Item { id: all, enabled: true, .. },
        ContextMenuItem::Item { id: source, label, enabled: true, .. },
    ] if copy == "copy" && all == "select-all" && source == "copy-source" && label == "Copy as Markdown"));

    choose(&mut ui.source, &request, Some("copy"));
    let write = ui.source.take_effect().unwrap();
    assert_eq!(write.scope, request.scope);
    assert_ne!(write.id, request.id);
    assert!(
        matches!(&write.payload, EffectPayload::ClipboardWriteContent(content) if *content == *keyboard)
    );
    ui.source.complete_effect(EffectCompletion {
        id: write.id,
        op: write.payload.op(),
        result: EffectResult::Unit,
    });
    assert!(ui.source.take_effect().is_none());

    let elsewhere = caret(&ui, "A different paragraph", 3);
    let request = right_click(&mut ui.source, elsewhere);
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected native menu");
    };
    assert!(ui.source.selected_text().is_none());
    assert!(
        matches!(&menu.items[0], ContextMenuItem::Item { id, enabled: false, .. } if id == "copy")
    );
    choose(&mut ui.source, &request, Some("copy"));
    assert!(
        ui.source.take_effect().is_none(),
        "disabled Copy must not write"
    );
}

#[test]
fn markdown_context_menu_select_all_source_copy_keyboard_and_stale_results() {
    use plico::MenuKeyboardFocus;
    use plico_renderer::platform::EffectPayload;

    let markdown = "# Title\n\nA **formatted** paragraph.\n";
    let mut ui = preview(markdown);
    let point = caret(&ui, "Title", 2);
    let request = right_click(&mut ui.source, point);
    choose(&mut ui.source, &request, Some("copy-source"));
    let Some(write) = ui.source.take_effect() else {
        panic!("expected source copy");
    };
    let EffectPayload::ClipboardWriteContent(content) = write.payload else {
        panic!("expected Markdown clipboard data");
    };
    assert_eq!(content.text.as_deref(), Some(markdown));
    assert_eq!(content.formats["text/markdown"], markdown.as_bytes());

    let request = right_click(&mut ui.source, point);
    choose(&mut ui.source, &request, Some("select-all"));
    assert_eq!(
        ui.source.selected_text().as_deref(),
        Some("Title\n\nA formatted paragraph.")
    );
    ui.frame();
    let selected = plico_tree::style::resolve_color(&ui.view().theme(), Color::Selection);
    let highlights = ui.scene.flattened().commands.into_iter().filter(|command| {
        matches!(command, plico_renderer::PaintCommand::Fill { brush, .. } if *brush == selected.into())
    }).count();
    assert_eq!(highlights, 2);

    assert!(
        ui.source
            .handle_event(UiEvent::Key(KeyEvent::logical(
                KeyPhase::Down,
                "F10",
                Modifiers::SHIFT
            )))
            .handled
    );
    let request = ui.source.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected keyboard menu");
    };
    assert_eq!(menu.keyboard_focus, Some(MenuKeyboardFocus::First));
    assert!(menu.position.is_some());

    // A result from a dismissed popup cannot copy from a later selection.
    ui.source.handle_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Escape",
        Modifiers::empty(),
    )));
    choose(&mut ui.source, &request, Some("copy-source"));
    assert!(ui.source.take_effect().is_none());
}
