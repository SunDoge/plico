use super::*;

fn selection_pointer(
    position: plico_renderer::Point,
    phase: plico_renderer::PointerPhase,
) -> UiEvent {
    use plico_renderer::{PointerButton, PointerPhase};
    UiEvent::mouse(
        phase,
        position,
        matches!(phase, PointerPhase::Down | PointerPhase::Up).then_some(PointerButton::Primary),
        u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
        Modifiers::empty(),
    )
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
    let mut frames = EditorFrames::new(&mut host, 250);
    frames.draw(&mut host);
    focus_note(&mut host);
    frames.draw(&mut host);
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
    let mut frames = EditorFrames::new(&mut host, 240);
    frames.draw(&mut host);
    focus_note(&mut host);
    frames.draw(&mut host);

    let page_down = key("PageDown", Modifiers::SHIFT);
    host.prepare_for_input(&mut frames.text, &page_down)
        .unwrap();
    assert!(host.handle_event(page_down).handled);
    let [anchor, down] = document.selection();
    assert_eq!(anchor, start);
    assert_eq!(down % row.len(), 5);
    assert!(down > start + 4 * row.len());

    let page_up = key("PageUp", Modifiers::SHIFT);
    host.prepare_for_input(&mut frames.text, &page_up).unwrap();
    assert!(host.handle_event(page_up).handled);
    assert_eq!(document.selection(), [start, start]);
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
