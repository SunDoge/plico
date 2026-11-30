use plico::prelude::UiContext;
use plico_editor::richtext::{Document, RichTextEditor};
use plico_markdown::{RevealUnit, Stream};
use plico_renderer::{
    ClipboardRequest, FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton,
    PointerEvent, PointerPhase, PointerProperties, TextContext, UiEvent, Widget, WidgetGeometry,
    WidgetHarness,
    platform::{EffectCompletion, EffectResult},
    scene::layout_node_paragraph,
};
use plico_runtime::{HostView, Source};

struct Preview(Stream);

impl HostView for Preview {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.0.show(cx);
    }
}

fn caret(source: &Source<Preview>, text: &mut TextContext, shown: &str, byte: usize) -> Point {
    let node = source
        .placed_nodes()
        .iter()
        .find(|node| node.paint.text.as_deref() == Some(shown))
        .unwrap();
    let layout = layout_node_paragraph(text, node).unwrap();
    let rect = layout.caret_rect(byte).unwrap();
    Point {
        x: f64::from(node.content_origin[0] + rect[0]) + 0.1,
        y: f64::from(node.content_origin[1] + (rect[1] + rect[3]) * 0.5),
    }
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

fn preview(markdown: &str) -> (Source<Preview>, TextContext) {
    let mut stream = Stream::default();
    stream.unit = RevealUnit::AtOnce;
    stream.reduced_motion = true;
    stream.push(markdown);
    let mut source = Source::new(Preview(stream));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 280);
    (source, text)
}

#[test]
fn markdown_preview_copies_cross_block_selection_into_rich_text_editor() {
    let (mut source, mut text) = preview("### Title\n\nFirst **中文** [guide words](/docs), then.");
    let a = caret(&source, &mut text, "Title", 0);
    let shown = "First 中文 guide words, then.";
    let b = caret(&source, &mut text, shown, shown.find(" words").unwrap());
    // Reversed dragging exercises ordering by visible document position.
    source.handle_event(pointer(PointerPhase::Down, b));
    source.handle_event(pointer(PointerPhase::Move, a));
    source.handle_event(pointer(PointerPhase::Up, a));
    assert_eq!(
        source.selected_text().as_deref(),
        Some("Title\n\nFirst 中文 guide")
    );

    let Some(ClipboardRequest::WriteContent(content)) =
        source.handle_event(key("c", false)).clipboard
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
        source.handle_event(key("c", true)).clipboard
    else {
        panic!("expected Markdown source clipboard data");
    };
    assert_eq!(markdown.text.as_deref(), Some(expected));
    assert!(markdown.html.is_none());
}

#[test]
fn copying_part_of_struck_text_keeps_the_decoration_in_rich_formats() {
    let (mut source, mut text) = preview("Keep ~~first draft~~ here.");
    let shown = "Keep first draft here.";
    let from = caret(&source, &mut text, shown, 11);
    let to = caret(&source, &mut text, shown, 16);
    source.handle_event(pointer(PointerPhase::Down, from));
    source.handle_event(pointer(PointerPhase::Move, to));
    source.handle_event(pointer(PointerPhase::Up, to));
    let Some(ClipboardRequest::WriteContent(content)) =
        source.handle_event(key("c", false)).clipboard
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
    let (mut source, mut text) = preview(markdown);
    let point = caret(&source, &mut text, "Title", 2);
    source.handle_event(pointer(PointerPhase::Down, point));
    source.handle_event(pointer(PointerPhase::Up, point));
    assert!(source.handle_event(key("c", false)).clipboard.is_none());
    let Some(ClipboardRequest::WriteContent(content)) =
        source.handle_event(key("c", true)).clipboard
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

fn right_click(source: &mut Source<Preview>, point: Point) -> plico_renderer::EffectRequest {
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
    source: &mut Source<Preview>,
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

    let (mut source, mut text) = preview("Some **selected text**\n\nA different paragraph");
    let start = caret(&source, &mut text, "Some selected text", 5);
    let end = caret(&source, &mut text, "Some selected text", 13);
    let inside = caret(&source, &mut text, "Some selected text", 8);
    source.handle_event(pointer(PointerPhase::Down, start));
    source.handle_event(pointer(PointerPhase::Move, end));
    source.handle_event(pointer(PointerPhase::Up, end));
    assert_eq!(source.selected_text().as_deref(), Some("selected"));
    let Some(ClipboardRequest::WriteContent(keyboard)) =
        source.handle_event(key("c", false)).clipboard
    else {
        panic!("expected keyboard copy");
    };

    let request = right_click(&mut source, inside);
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected native menu");
    };
    assert_eq!(source.selected_text().as_deref(), Some("selected"));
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

    choose(&mut source, &request, Some("copy"));
    let write = source.take_effect().unwrap();
    assert_eq!(write.scope, request.scope);
    assert_ne!(write.id, request.id);
    assert!(
        matches!(&write.payload, EffectPayload::ClipboardWriteContent(content) if *content == *keyboard)
    );
    source.complete_effect(EffectCompletion {
        id: write.id,
        op: write.payload.op(),
        result: EffectResult::Unit,
    });
    assert!(source.take_effect().is_none());

    let elsewhere = caret(&source, &mut text, "A different paragraph", 3);
    let request = right_click(&mut source, elsewhere);
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected native menu");
    };
    assert!(source.selected_text().is_none());
    assert!(
        matches!(&menu.items[0], ContextMenuItem::Item { id, enabled: false, .. } if id == "copy")
    );
    choose(&mut source, &request, Some("copy"));
    assert!(
        source.take_effect().is_none(),
        "disabled Copy must not write"
    );
}

#[test]
fn markdown_context_menu_select_all_source_copy_keyboard_and_stale_results() {
    use plico::MenuKeyboardFocus;
    use plico_renderer::platform::EffectPayload;

    let markdown = "# Title\n\nA **formatted** paragraph.\n";
    let (mut source, mut text) = preview(markdown);
    let point = caret(&source, &mut text, "Title", 2);
    let request = right_click(&mut source, point);
    choose(&mut source, &request, Some("copy-source"));
    let Some(write) = source.take_effect() else {
        panic!("expected source copy");
    };
    let EffectPayload::ClipboardWriteContent(content) = write.payload else {
        panic!("expected Markdown clipboard data");
    };
    assert_eq!(content.text.as_deref(), Some(markdown));
    assert_eq!(content.formats["text/markdown"], markdown.as_bytes());

    let request = right_click(&mut source, point);
    choose(&mut source, &request, Some("select-all"));
    assert_eq!(
        source.selected_text().as_deref(),
        Some("Title\n\nA formatted paragraph.")
    );
    source.build_frame(&mut text, 400, 280);
    assert_eq!(
        source
            .placed_nodes()
            .iter()
            .filter(|node| !node.paint.selection_rects.is_empty())
            .count(),
        2
    );

    assert!(
        source
            .handle_event(UiEvent::Key(KeyEvent::logical(
                KeyPhase::Down,
                "F10",
                Modifiers::SHIFT
            )))
            .handled
    );
    let request = source.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected keyboard menu");
    };
    assert_eq!(menu.keyboard_focus, Some(MenuKeyboardFocus::First));
    assert!(menu.position.is_some());

    // A result from a dismissed popup cannot copy from a later selection.
    source.handle_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Escape",
        Modifiers::empty(),
    )));
    choose(&mut source, &request, Some("copy-source"));
    assert!(source.take_effect().is_none());
}

#[test]
fn markdown_tables_share_intrinsic_columns_and_scroll_horizontally() {
    use plico_renderer::{GesturePhase, WheelDeltaMode, WheelEvent, style::TextAlign};

    let (mut source, mut text) = preview(concat!(
        "| Left | Center | Right |\n",
        "| :--- | :---: | ---: |\n",
        "| A deliberately long cell with several wrapping words. A deliberately long cell again. | centered | 42 |\n",
        "| short | much wider than the header | 9 |\n",
        "\nAfter the table",
    ));
    source.build_frame(&mut text, 225, 340);
    let find = |label: &str| {
        source
            .placed_nodes()
            .iter()
            .find(|node| node.paint.text.as_deref() == Some(label))
            .unwrap()
    };
    let left = find("Left");
    let center = find("Center");
    let right = find("Right");
    assert_eq!(left.paint.text_align, TextAlign::Start);
    assert_eq!(center.paint.text_align, TextAlign::Center);
    assert_eq!(right.paint.text_align, TextAlign::End);
    assert_eq!(left.content_size[0], find("short").content_size[0]);
    assert_eq!(
        center.content_size[0],
        find("much wider than the header").content_size[0]
    );
    assert!(left.content_size[0] <= 360.1, "{:?}", left.content_size);
    let long = find(
        "A deliberately long cell with several wrapping words. A deliberately long cell again.",
    );
    assert!(
        long.content_size[1] > left.content_size[1],
        "{:?}",
        long.content_size
    );
    let viewport = |source: &Source<Preview>| {
        source
            .placed_nodes()
            .iter()
            .find(|node| node.scroll.scrollable[0] && node.scroll.range[0] > 0.)
            .map(|node| (node.rect, node.scroll.offset, node.scroll.range))
            .unwrap_or_else(|| {
                panic!(
                    "no horizontal viewport: {:?}",
                    source
                        .placed_nodes()
                        .iter()
                        .map(|n| (n.paint.text.as_deref(), n.rect, n.scroll.range))
                        .collect::<Vec<_>>()
                )
            })
    };
    let (rect, _, range) = viewport(&source);
    assert!((rect[2] - rect[0] - 225.).abs() < 0.5, "{rect:?}");
    assert!(range[0] > 100.);
    let position = Point {
        x: f64::from(rect[0]) + 30.,
        y: f64::from(rect[1]) + 20.,
    };
    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position,
                delta_x: 64.,
                delta_y: 0.,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }))
            .handled
    );
    source.build_frame(&mut text, 225, 340);
    assert_eq!(viewport(&source).1[0], 64.);
    let tail = source
        .placed_nodes()
        .iter()
        .find(|node| node.paint.text.as_deref() == Some("After the table"))
        .unwrap();
    assert_eq!(tail.content_origin[0], 0.);
}

#[test]
fn markdown_table_copy_keeps_tabs_rows_alignment_and_complete_markup() {
    let markdown = "| 左 | Centered | Total |\n| :--- | :---: | ---: |\n| **Bold** | | `2` |\n| Bottom | End | 3 |\n";
    let (mut source, mut text) = preview(markdown);
    let at = caret(&source, &mut text, "Bold", 2);
    source.handle_event(pointer(PointerPhase::Down, at));
    source.handle_event(pointer(PointerPhase::Up, at));
    source.handle_event(key("a", false));
    let Some(ClipboardRequest::WriteContent(content)) =
        source.handle_event(key("c", false)).clipboard
    else {
        panic!("expected rich clipboard data");
    };
    assert_eq!(
        content.text.as_deref(),
        Some("左\tCentered\tTotal\nBold\t\t2\nBottom\tEnd\t3")
    );
    assert_eq!(
        content.formats["text/markdown"],
        markdown.trim_end().as_bytes()
    );
    let html = content.html.as_deref().unwrap();
    assert!(
        html.contains("<table>")
            && html.contains("<strong>Bold</strong>")
            && html.contains("text-align: right"),
        "{html}"
    );

    let a = caret(&source, &mut text, "Bold", 0);
    let b = caret(&source, &mut text, "Bold", 4);
    source.handle_event(pointer(PointerPhase::Down, a));
    source.handle_event(pointer(PointerPhase::Move, b));
    source.handle_event(pointer(PointerPhase::Up, b));
    let Some(ClipboardRequest::WriteContent(content)) =
        source.handle_event(key("c", false)).clipboard
    else {
        panic!("expected one-cell clipboard data");
    };
    assert_eq!(content.text.as_deref(), Some("Bold"));
    assert_eq!(content.formats["text/markdown"], b"**Bold**");
}

#[test]
fn open_table_columns_keep_their_width_when_streamed_markup_closes() {
    let (mut source, mut text) = preview("| Name | Count |\n| --- | ---: |\n| **Tall letters");
    let width = |source: &Source<Preview>| {
        source
            .placed_nodes()
            .iter()
            .find(|n| n.paint.text.as_deref() == Some("Name"))
            .unwrap()
            .content_size[0]
    };
    let initial = width(&source);
    source.update(|view| view.0.push("** | 2 |\n"));
    source.build_frame(&mut text, 400, 280);
    assert!(
        width(&source) >= initial - 0.05,
        "{initial} -> {}",
        width(&source)
    );
    source.update(|view| view.0.finish());
    source.build_frame(&mut text, 400, 280);
    assert!(
        width(&source) < initial - 1.,
        "{initial} -> {}",
        width(&source)
    );
}

fn opened_url(source: &mut Source<Preview>) -> String {
    let request = source
        .take_effect()
        .expect("expected link activation effect");
    let plico_renderer::platform::EffectPayload::OpenUrl { url } = &request.payload else {
        panic!("expected the host's OpenUrl operation");
    };
    source.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::Unit,
    });
    url.clone()
}

#[test]
fn table_header_link_is_named_and_activates_from_its_text_fragment() {
    use plico_renderer::{SemanticAction, SemanticRole, style::CursorStyle};

    let (mut source, mut text) = preview(
        "| [Name](https://example.org \"Documentation\") | Size |\n|---|---:|\n| a.txt | 1 KB |",
    );
    source.set_semantics_enabled(true);
    let snapshot = source.semantic_snapshot().unwrap();
    for label in ["Name", "Size"] {
        assert!(
            snapshot
                .node_by_role(SemanticRole::ColumnHeader, label, None)
                .is_some()
        );
    }
    let link = snapshot
        .node_by_role(SemanticRole::Link, "Name", None)
        .unwrap();
    assert_eq!(
        link.relations
            .as_ref()
            .and_then(|r| r.description.as_deref()),
        Some("Documentation")
    );
    assert!(link.bounds[0] < link.bounds[2]);
    let at = caret(&source, &mut text, "Name", 2);
    source.handle_event(pointer(PointerPhase::Move, at));
    assert_eq!(source.pointer_cursor(), CursorStyle::Pointer);
    source.handle_event(pointer(PointerPhase::Down, at));
    source.handle_event(pointer(PointerPhase::Up, at));
    assert_eq!(opened_url(&mut source), "https://example.org");

    assert!(source.handle_semantic_action(SemanticAction::Click { target: link.id }));
    assert_eq!(opened_url(&mut source), "https://example.org");
}

#[test]
fn links_keep_shared_paragraph_selection_and_only_activate_on_click() {
    let (mut source, mut text) = preview("before [documentation](https://example.org) after");
    let shown = "before documentation after";
    let inside = caret(&source, &mut text, shown, 9);
    let outside = caret(&source, &mut text, shown, shown.len() - 1);
    source.handle_event(pointer(PointerPhase::Down, inside));
    source.handle_event(pointer(PointerPhase::Move, outside));
    source.handle_event(pointer(PointerPhase::Up, outside));
    assert!(
        source.take_effect().is_none(),
        "dragging a link must not open it"
    );
    assert!(source.selected_text().unwrap().contains("mentation afte"));

    let inside = caret(&source, &mut text, shown, 12);
    source.handle_event(pointer(PointerPhase::Down, inside));
    source.handle_event(pointer(PointerPhase::Move, outside));
    source.handle_event(pointer(PointerPhase::Move, inside));
    source.handle_event(pointer(PointerPhase::Up, inside));
    assert!(
        source.take_effect().is_none(),
        "returning after a drag must not open it"
    );

    source.handle_event(pointer(PointerPhase::Down, outside));
    source.handle_event(pointer(PointerPhase::Up, outside));
    assert!(source.take_effect().is_none());
}

#[test]
fn tabs_visit_inline_links_in_order_and_ignore_unsupported_destinations() {
    use plico_renderer::SemanticRole;
    let (mut source, mut text) = preview(
        "See [one](https://one.example) and [two](https://two.example), [local](file:///tmp/bad), [script](javascript:alert(1)).",
    );
    source.set_semantics_enabled(true);
    let first = source.semantic_snapshot().unwrap();
    let one = first
        .node_by_role(SemanticRole::Link, "one", None)
        .unwrap()
        .id;
    let two = first
        .node_by_role(SemanticRole::Link, "two", None)
        .unwrap()
        .id;
    assert_eq!(
        first
            .nodes
            .iter()
            .filter(|node| node.role == SemanticRole::Link)
            .count(),
        2
    );
    let send = |source: &mut Source<Preview>, value, modifiers| {
        assert!(
            source
                .handle_event(UiEvent::Key(KeyEvent::logical(
                    KeyPhase::Down,
                    value,
                    modifiers
                )))
                .handled
        );
    };
    send(&mut source, "Tab", Modifiers::empty());
    source.build_frame(&mut text, 400, 280);
    assert_eq!(source.semantic_snapshot().unwrap().focus, Some(one));
    assert!(
        source
            .placed_nodes()
            .iter()
            .any(|node| !node.paint.selection_rects.is_empty())
    );
    send(&mut source, "Enter", Modifiers::empty());
    assert_eq!(opened_url(&mut source), "https://one.example");

    send(&mut source, "Tab", Modifiers::empty());
    assert_eq!(source.semantic_snapshot().unwrap().focus, Some(two));
    send(&mut source, "Enter", Modifiers::empty());
    assert_eq!(opened_url(&mut source), "https://two.example");
    send(&mut source, "Tab", Modifiers::SHIFT);
    assert_eq!(source.semantic_snapshot().unwrap().focus, Some(one));
}

#[test]
fn streamed_append_keeps_link_focus_and_replacement_rejects_stale_activation() {
    use plico_renderer::{SemanticAction, SemanticRole};

    let (mut source, mut text) = preview("See [one](https://one.example)");
    source.set_semantics_enabled(true);
    let one = source
        .semantic_snapshot()
        .unwrap()
        .node_by_role(SemanticRole::Link, "one", None)
        .unwrap()
        .id;
    source.handle_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Tab",
        Modifiers::empty(),
    )));
    source.update(|view| view.0.push(" and [two](https://two.example)"));
    source.build_frame(&mut text, 400, 280);
    assert_eq!(source.semantic_snapshot().unwrap().focus, Some(one));
    assert!(source.handle_semantic_action(SemanticAction::Click { target: one }));
    assert_eq!(opened_url(&mut source), "https://one.example");

    source.update(|view| {
        let mut replacement = Stream::default();
        replacement.reduced_motion = true;
        replacement.push("See [one](https://replacement.example)");
        replacement.finish();
        view.0 = replacement;
    });
    source.build_frame(&mut text, 400, 280);
    let current = source
        .semantic_snapshot()
        .unwrap()
        .node_by_role(SemanticRole::Link, "one", None)
        .unwrap()
        .id;
    assert_ne!(current, one);
    assert!(!source.handle_semantic_action(SemanticAction::Click { target: one }));
    assert!(source.take_effect().is_none());
}

#[test]
fn tab_reveals_an_inline_link_inside_a_horizontally_scrolled_table() {
    let (mut source, mut text) = preview(concat!(
        "| A deliberately wide heading which reaches the natural column cap. | [Reference](https://example.org) |\n",
        "| --- | --- |\n",
        "| content | more |",
    ));
    source.build_frame(&mut text, 160, 280);
    let offset = |source: &Source<Preview>| {
        source
            .placed_nodes()
            .iter()
            .find(|node| node.scroll.scrollable[0])
            .unwrap()
            .scroll
            .offset[0]
    };
    assert_eq!(offset(&source), 0.);
    assert!(
        source
            .handle_event(UiEvent::Key(KeyEvent::logical(
                KeyPhase::Down,
                "Tab",
                Modifiers::empty()
            )))
            .handled
    );
    source.build_frame(&mut text, 160, 280);
    assert!(offset(&source) > 100., "offset = {}", offset(&source));
    source.handle_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Enter",
        Modifiers::empty(),
    )));
    assert_eq!(opened_url(&mut source), "https://example.org");
}

#[test]
fn wrapped_inline_links_activate_from_later_lines() {
    let label = "an inline text link which naturally wraps over multiple lines";
    let (mut source, mut text) = preview(&format!("Prefix [{label}](https://example.org) suffix"));
    source.build_frame(&mut text, 135, 280);
    let shown = format!("Prefix {label} suffix");
    let first = caret(&source, &mut text, &shown, 9);
    let later = caret(
        &source,
        &mut text,
        &shown,
        shown.find("multiple").unwrap() + 2,
    );
    assert!(later.y > first.y);
    source.handle_event(pointer(PointerPhase::Down, later));
    source.handle_event(pointer(PointerPhase::Up, later));
    assert_eq!(opened_url(&mut source), "https://example.org");
}

#[test]
fn recursive_copy_preserves_quote_list_and_table_markdown_without_visual_markers() {
    let markdown = concat!(
        "> ## Section\n",
        ">\n",
        "> 2) **Item**\n",
        "> 3) [x] Task\n",
        ">\n",
        "> | Name | Count |\n",
        "> | --- | ---: |\n",
        "> | Row | 3 |\n",
    );
    let (mut source, mut text) = preview(markdown);
    let at = caret(&source, &mut text, "Section", 1);
    source.handle_event(pointer(PointerPhase::Down, at));
    source.handle_event(pointer(PointerPhase::Up, at));
    source.handle_event(key("a", false));
    let Some(ClipboardRequest::WriteContent(content)) =
        source.handle_event(key("c", false)).clipboard
    else {
        panic!("the structural selection should have rich clipboard content");
    };
    assert_eq!(
        content.text.as_deref(),
        Some("Section\nItem\nTask\nName\tCount\nRow\t3")
    );
    assert_eq!(
        content.formats["text/markdown"],
        markdown.trim_end().as_bytes()
    );
    let html = content.html.unwrap();
    assert!(
        html.contains("<blockquote>")
            && html.contains("<ol start=\"2\">")
            && html.contains("<table>"),
        "{html}"
    );
}
