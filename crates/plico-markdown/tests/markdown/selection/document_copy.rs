use super::{caret, copy, drag, key, pointer, stream};
use plico_editor::richtext::{Document, RichTextEditor};
use plico_markdown::Stream;
use plico_renderer::{Widget, WidgetGeometry, WidgetHarness, platform::EffectResult};
use plico_tree::testing::prelude::*;

fn preview(markdown: &str) -> TreeTester<TestState<Stream>> {
    TreeTester::render_with((400., 280.), stream(markdown), |stream, ui| {
        stream.show(ui);
    })
}

#[test]
fn markdown_preview_copies_cross_block_selection_into_rich_text_editor() {
    let mut ui = preview("### Title\n\nFirst **中文** [guide words](/docs), then.");
    let a = caret(&ui, "Title", 0);
    let shown = "First 中文 guide words, then.";
    let b = caret(&ui, shown, shown.find(" words").unwrap());
    // Reversed dragging exercises ordering by visible document position.
    drag(&mut ui.source, b, a);
    assert_eq!(
        ui.source.selected_text().as_deref(),
        Some("Title\n\nFirst 中文 guide")
    );

    let content = copy(&mut ui.source, false);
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
    editor
        .widget_mut()
        .complete_effect(request.reply(EffectResult::ClipboardContent(content)));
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

    let markdown = copy(&mut ui.source, true);
    assert_eq!(markdown.text.as_deref(), Some(expected));
    assert!(markdown.html.is_none());
}

#[test]
fn copying_part_of_struck_text_keeps_the_decoration_in_rich_formats() {
    let mut ui = preview("Keep ~~first draft~~ here.");
    let shown = "Keep first draft here.";
    let from = caret(&ui, shown, 11);
    let to = caret(&ui, shown, 16);
    drag(&mut ui.source, from, to);
    let content = copy(&mut ui.source, false);
    assert_eq!(content.text.as_deref(), Some("draft"));
    assert_eq!(content.formats["text/markdown"], b"~~draft~~");
    assert!(content.html.unwrap().contains("<del>draft</del>"));
}

#[test]
fn copy_as_markdown_from_a_caret_uses_the_whole_visible_source() {
    let markdown = "Title\n\nA **bold** paragraph.\n";
    let mut ui = preview(markdown);
    let point = caret(&ui, "Title", 2);
    ui.handle_event(pointer(PointerPhase::Down, point));
    ui.handle_event(pointer(PointerPhase::Up, point));
    assert!(ui.handle_event(key("c", false)).clipboard.is_none());
    let content = copy(&mut ui.source, true);
    assert_eq!(content.text.as_deref(), Some(markdown));
}

fn menu_button(phase: PointerPhase, position: Point) -> UiEvent {
    PointerButton::Secondary.at(phase, position)
}

fn right_click(
    source: &mut TreeSource<TestState<Stream>>,
    point: Point,
) -> plico_renderer::EffectRequest {
    source
        .handle_event(menu_button(PointerPhase::Down, point))
        .assert_handled();
    if cfg!(target_os = "windows") {
        assert!(
            source.take_effect().is_none(),
            "Windows opens the popup on release"
        );
        source
            .handle_event(menu_button(PointerPhase::Up, point))
            .assert_handled();
    }
    source.take_effect().expect("selection context menu effect")
}

fn choose(
    source: &mut TreeSource<TestState<Stream>>,
    request: &plico_renderer::EffectRequest,
    command: Option<&str>,
) {
    source.complete_effect(request.reply(EffectResult::ContextMenuSelection(
        command.map(str::to_owned),
    )));
}

#[test]
fn markdown_context_menu_reuses_selection_copy_data_and_native_effects() {
    use plico::ContextMenuItem;
    use plico_renderer::platform::EffectPayload;

    let mut ui = preview("Some **selected text**\n\nA different paragraph");
    let start = caret(&ui, "Some selected text", 5);
    let end = caret(&ui, "Some selected text", 13);
    let inside = caret(&ui, "Some selected text", 8);
    drag(&mut ui.source, start, end);
    assert_eq!(ui.source.selected_text().as_deref(), Some("selected"));
    let keyboard = copy(&mut ui.source, false);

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
    std::assert_matches!(&menu.items[..], [
        ContextMenuItem::Item { id: copy, enabled: true, .. },
        ContextMenuItem::Separator,
        ContextMenuItem::Item { id: all, enabled: true, .. },
        ContextMenuItem::Item { id: source, label, enabled: true, .. },
    ] if copy == "copy" && all == "select-all" && source == "copy-source" && label == "Copy as Markdown");

    choose(&mut ui.source, &request, Some("copy"));
    let write = ui.source.take_effect().unwrap();
    assert_eq!(write.scope, request.scope);
    assert_ne!(write.id, request.id);
    std::assert_matches!(
        &write.payload,
        EffectPayload::ClipboardWriteContent(content) if *content == keyboard
    );
    ui.source.complete_effect(write.reply(EffectResult::Unit));
    assert!(ui.source.take_effect().is_none());

    let elsewhere = caret(&ui, "A different paragraph", 3);
    let request = right_click(&mut ui.source, elsewhere);
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected native menu");
    };
    assert!(ui.source.selected_text().is_none());
    std::assert_matches!(
        &menu.items[0],
        ContextMenuItem::Item { id, enabled: false, .. } if id == "copy"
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
    let highlights = ui.scene.count_commands(
        |command| matches!(command, PaintCommand::Fill { brush, .. } if *brush == selected.into()),
    );
    assert_eq!(highlights, 2);

    ui.handle_event(UiEvent::key_down("F10", Modifiers::SHIFT))
        .assert_handled();
    let request = ui.source.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected keyboard menu");
    };
    assert_eq!(menu.keyboard_focus, Some(MenuKeyboardFocus::First));
    assert!(menu.position.is_some());

    // A result from a dismissed popup cannot copy from a later selection.
    ui.handle_event(UiEvent::key_down("Escape", Modifiers::empty()));
    choose(&mut ui.source, &request, Some("copy-source"));
    assert!(ui.source.take_effect().is_none());
}
