use super::*;

fn alt_click(widget: &mut TerminalWidget, col: usize, row: usize) -> Vec<u8> {
    widget.dispatch_native_event(&pointer_with_modifiers(
        PointerPhase::Down,
        (col as f64 + 0.25) * f64::from(DEFAULT_CELL_WIDTH),
        (row as f64 + 0.25) * f64::from(DEFAULT_LINE_HEIGHT),
        1,
        Modifiers::ALT,
    ));
    widget.take_input()
}

fn marks(widget: &mut TerminalWidget) -> Vec<TerminalPrompt> {
    widget
        .snapshot_frame(
            widget.size.columns as f32 * DEFAULT_CELL_WIDTH,
            widget.size.rows as f32 * DEFAULT_LINE_HEIGHT,
            1.,
        )
        .rows
        .iter()
        .map(|row| row.prompt)
        .collect()
}

#[test]
fn fragmented_shell_marks_follow_the_grid_and_reset() {
    use TerminalPrompt::{Continuation, None, Start};
    let mut w = TerminalWidget::headless(10, 4);
    for byte in b"out\r\n\x1b]133;A\x1b\\$ \x1b]133;B\x07echo hello world" {
        w.feed(&[*byte]);
    }
    assert_eq!(marks(&mut w), [None, Start, Continuation, None]);
    w.feed(b"\r\n\x1b]133;C\x07out\r\n\x1b]133;D;0\x07");
    w.feed(b"more\r\n\x1b]133;A\x07$ ");
    assert!(w.scroll_to_prompt(false));
    assert_eq!(marks(&mut w)[0], Start);
    assert!(w.scroll_to_prompt(true));
    w.feed(b"\x1b[2J\x1b[H");
    assert_eq!(marks(&mut w), [None; 4]);
    w.feed(b"\x1bc");
    assert_eq!(marks(&mut w), [None; 4]);
    w.feed(b"\x1b[2;1H\x1b]133;P;k=s\x07");
    assert_eq!(marks(&mut w)[1], Continuation);
}

#[test]
fn alt_click_moves_over_wide_and_combining_input_but_not_past_it() {
    let mut w = TerminalWidget::headless(20, 3);
    w.feed("\x1b]133;A\x07$ 界e\u{301}  ".as_bytes());
    assert_eq!(alt_click(&mut w, 2, 0), b"\x1b[D".repeat(5));
    assert_eq!(alt_click(&mut w, 19, 0), b"");
    assert!(!w.selecting);
    w.feed(b"\x1b[?1h\x1b[1;3H");
    assert_eq!(alt_click(&mut w, 19, 0), b"\x1bOC".repeat(3));
}

#[test]
fn alt_click_counts_hard_breaks_and_wraps_and_stays_in_one_prompt() {
    let mut w = TerminalWidget::headless(6, 5);
    w.feed(b"\x1b]133;A\x07$ 123456\r\n\x1b]133;P;k=s\x07ab");
    assert_eq!(alt_click(&mut w, 4, 0), b"\x1b[D".repeat(7));
    w.feed(b"\x1b[4;1H\x1b]133;A\x07$ \x1b[3;3H");
    assert_eq!(alt_click(&mut w, 1, 3), b"");
    assert!(w.selecting);
}

#[test]
fn alternate_screen_and_scrollback_never_move_shell_cursor() {
    let mut w = TerminalWidget::headless(10, 2);
    w.feed(b"\x1b]133;A\x07aa\r\nbb\r\n\x1b]133;A\x07$ cmd");
    assert!(w.scroll_to_prompt(false));
    assert!(alt_click(&mut w, 0, 1).is_empty());
    assert!(w.selecting);
    w.finish_selection_gesture();
    w.feed(b"\x1b[?1049h\x1b]133;A\x07alt");
    assert!(alt_click(&mut w, 0, 0).is_empty());
    assert!(w.selecting);
}

#[test]
fn fragmented_osc7_updates_directory_once_at_the_terminator() {
    let mut w = TerminalWidget::headless(20, 4);
    for byte in b"\x1b]7;file://localhost/tmp/%E6%BC%AB%20a" {
        w.feed(&[*byte]);
        w.poll_async();
        assert!(w.take_node_event().is_none());
    }
    w.feed(b"\x1b");
    w.feed(b"\\");
    w.poll_async();
    let event = w.take_node_event().expect("directory change");
    assert_eq!(event.event_code, event::TERMINALCWDCHANGE);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&event.json).unwrap()["path"],
        "/tmp/漫 a"
    );
}
