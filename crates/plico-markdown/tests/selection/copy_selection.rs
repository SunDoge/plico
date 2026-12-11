use super::{Preview, caret, key, opened_url, pointer, preview};
use plico_renderer::{
    ClipboardRequest, FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerPhase, UiEvent,
};
use plico_tree::{TreeTester, prelude::*};

#[test]
fn markdown_tables_share_intrinsic_columns_and_scroll_horizontally() {
    use plico_renderer::{GesturePhase, WheelDeltaMode, WheelEvent};

    let mut ui = preview(concat!(
        "| Left | Center | Right |\n",
        "| :--- | :---: | ---: |\n",
        "| A deliberately long cell with several wrapping words. A deliberately long cell again. | centered | 42 |\n",
        "| short | much wider than the header | 9 |\n",
        "\nAfter the table",
    ));
    ui.resize(225, 340);
    let bounds = |label| ui.text_bounds(label).unwrap();
    let left = bounds("Left");
    let center = bounds("Center");
    let right_number = bounds("42");
    assert!((ui.text_caret("Left", 0).unwrap().x0 - left.x0).abs() < 1.);
    let center_inset = ui.text_caret("Center", 0).unwrap().x0 - center.x0;
    let center_trailing = center.x1 - ui.text_caret("Center", 6).unwrap().x0;
    assert!(center_inset > 5. && (center_inset - center_trailing).abs() < 1.1);
    assert!((right_number.x1 - ui.text_caret("42", 2).unwrap().x0).abs() < 1.1);
    assert_eq!(left.width(), bounds("short").width());
    assert_eq!(center.width(), bounds("much wider than the header").width());
    assert!(left.width() <= 360.1, "{left:?}");
    let long = bounds(
        "A deliberately long cell with several wrapping words. A deliberately long cell again.",
    );
    assert!(long.height() > left.height(), "{long:?}");
    let (rect, _, range) = ui.scroll_viewports(ScrollAxis::Horizontal)[0];
    assert!((rect.width() - 225.).abs() < 0.5, "{rect:?}");
    assert!(range > 100.);
    let position = Point {
        x: rect.x0 + 30.,
        y: rect.y0 + 20.,
    };
    assert!(
        ui.source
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
    ui.frame();
    assert_eq!(ui.scroll_offsets(ScrollAxis::Horizontal), vec![64.]);
    assert_eq!(ui.text_bounds("After the table").unwrap().x0, 0.);
}

#[test]
fn markdown_table_copy_keeps_tabs_rows_alignment_and_complete_markup() {
    let markdown = "| 左 | Centered | Total |\n| :--- | :---: | ---: |\n| **Bold** | | `2` |\n| Bottom | End | 3 |\n";
    let mut ui = preview(markdown);
    let at = caret(&ui, "Bold", 2);
    ui.source.handle_event(pointer(PointerPhase::Down, at));
    ui.source.handle_event(pointer(PointerPhase::Up, at));
    ui.source.handle_event(key("a", false));
    let Some(ClipboardRequest::WriteContent(content)) =
        ui.source.handle_event(key("c", false)).clipboard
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

    let a = caret(&ui, "Bold", 0);
    let b = caret(&ui, "Bold", 4);
    ui.source.handle_event(pointer(PointerPhase::Down, a));
    ui.source.handle_event(pointer(PointerPhase::Move, b));
    ui.source.handle_event(pointer(PointerPhase::Up, b));
    let Some(ClipboardRequest::WriteContent(content)) =
        ui.source.handle_event(key("c", false)).clipboard
    else {
        panic!("expected one-cell clipboard data");
    };
    assert_eq!(content.text.as_deref(), Some("Bold"));
    assert_eq!(content.formats["text/markdown"], b"**Bold**");
}

#[test]
fn open_table_columns_keep_their_width_when_streamed_markup_closes() {
    let mut ui = preview("| Name | Count |\n| --- | ---: |\n| **Tall letters");
    let width = |ui: &TreeTester<Preview>| ui.text_bounds("Name").unwrap().width();
    let initial = width(&ui);
    ui.source.update(|view| view.stream.push("** | 2 |\n"));
    ui.frame();
    assert!(width(&ui) >= initial - 0.05, "{initial} -> {}", width(&ui));
    ui.source.update(|view| view.stream.finish());
    ui.frame();
    assert!(width(&ui) < initial - 1., "{initial} -> {}", width(&ui));
}

#[test]
fn table_header_link_is_named_and_activates_from_its_text_fragment() {
    use plico_renderer::{SemanticAction, SemanticRole, style::CursorStyle};

    let mut ui = preview(
        "| [Name](https://example.org \"Documentation\") | Size |\n|---|---:|\n| a.txt | 1 KB |",
    );
    let snapshot = ui.semantics();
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
    let at = caret(&ui, "Name", 2);
    ui.source.handle_event(pointer(PointerPhase::Move, at));
    assert_eq!(ui.source.pointer_cursor(), CursorStyle::Pointer);
    ui.source.handle_event(pointer(PointerPhase::Down, at));
    ui.source.handle_event(pointer(PointerPhase::Up, at));
    assert_eq!(opened_url(&mut ui), "https://example.org");

    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Click { target: link.id })
    );
    assert_eq!(opened_url(&mut ui), "https://example.org");
}

#[test]
fn tab_reveals_an_inline_link_inside_a_horizontally_scrolled_table() {
    let mut ui = preview(concat!(
        "| A deliberately wide heading which reaches the natural column cap. | [Reference](https://example.org) |\n",
        "| --- | --- |\n",
        "| content | more |",
    ));
    ui.resize(160, 280);
    let offset = |ui: &TreeTester<Preview>| ui.scroll_offsets(ScrollAxis::Horizontal)[0];
    assert_eq!(offset(&ui), 0.);
    assert!(
        ui.source
            .handle_event(UiEvent::Key(KeyEvent::logical(
                KeyPhase::Down,
                "Tab",
                Modifiers::empty()
            )))
            .handled
    );
    ui.frame();
    assert!(offset(&ui) > 100., "offset = {}", offset(&ui));
    ui.source.handle_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Enter",
        Modifiers::empty(),
    )));
    assert_eq!(opened_url(&mut ui), "https://example.org");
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
    let mut ui = preview(markdown);
    let at = caret(&ui, "Section", 1);
    ui.source.handle_event(pointer(PointerPhase::Down, at));
    ui.source.handle_event(pointer(PointerPhase::Up, at));
    ui.source.handle_event(key("a", false));
    let Some(ClipboardRequest::WriteContent(content)) =
        ui.source.handle_event(key("c", false)).clipboard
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
