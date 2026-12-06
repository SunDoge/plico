use plico_renderer::{
    ClipboardRequest, FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton,
    PointerEvent, PointerPhase, PointerProperties, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};
use std::time::Duration;

#[derive(Default)]
struct Example {
    clicks: usize,
}

impl TreeView for Example {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().selectable(true).gap(10.).show(ui, |ui| {
            text("Alpha beta").show(ui);
            if button("Excluded button").show(ui).clicked() {
                self.clicks += 1;
            }
            text("Cafe\u{301} · 👩‍💻").show(ui);
            column().selectable(true).show(ui, |ui| {
                text("An independent section").show(ui);
            });
        });
    }
}

fn send(test: &mut TreeTester<Example>, phase: PointerPhase, point: Point) {
    test.source.dispatch(
        &mut test.text,
        UiEvent::Pointer(PointerEvent {
            phase,
            position: point,
            button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
            buttons: u32::from(phase != PointerPhase::Up),
            modifiers: Modifiers::empty(),
            properties: PointerProperties::default(),
        }),
    );
    test.frame();
}

fn shortcut(test: &mut TreeTester<Example>, key: &str) -> Option<ClipboardRequest> {
    let modifiers = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    test.source
        .dispatch(
            &mut test.text,
            UiEvent::Key(KeyEvent::logical(KeyPhase::Down, key, modifiers)),
        )
        .clipboard
}

fn reference(test: &TreeTester<Example>, label: &str, start: bool) -> Point {
    let [left, top, right, bottom] = test.find(label).unwrap().bounds;
    Point {
        x: f64::from(if start { left + 1. } else { right - 1. }),
        y: f64::from((top + bottom) * 0.5),
    }
}

#[test]
fn drag_and_copy_cross_paragraphs_without_including_controls_or_nested_scopes() {
    let mut test = TreeTester::with_viewport(Example::default(), Size::new(300., 200.));
    let start = reference(&test, "Alpha beta", true);
    let end = reference(&test, "Cafe\u{301} · 👩‍💻", false);
    send(&mut test, PointerPhase::Down, start);
    send(&mut test, PointerPhase::Move, end);
    send(&mut test, PointerPhase::Up, end);
    assert_eq!(
        shortcut(&mut test, "c"),
        Some(ClipboardRequest::Write(
            "Alpha beta\nCafe\u{301} · 👩‍💻".into()
        ))
    );

    shortcut(&mut test, "a");
    assert_eq!(
        shortcut(&mut test, "c"),
        Some(ClipboardRequest::Write(
            "Alpha beta\nCafe\u{301} · 👩‍💻".into()
        ))
    );
    test.press_key("Escape");
    assert_eq!(shortcut(&mut test, "c"), None);
    shortcut(&mut test, "a");
    test.click_button("Excluded button");
    assert_eq!(test.view().clicks, 1);
    assert_eq!(shortcut(&mut test, "c"), None);
}

#[test]
fn repeated_clicks_select_whole_units_and_use_the_injected_clock() {
    let mut test = TreeTester::with_viewport(Example::default(), Size::new(300., 200.));
    let first = reference(&test, "Alpha beta", true);
    let word = Point {
        x: first.x + 8.,
        ..first
    };
    send(&mut test, PointerPhase::Move, word);
    assert_eq!(test.source.pointer_cursor(), CursorStyle::Text);
    for expected in [None, Some("Alpha"), Some("Alpha beta")] {
        send(&mut test, PointerPhase::Down, word);
        send(&mut test, PointerPhase::Up, word);
        assert_eq!(
            shortcut(&mut test, "c"),
            expected.map(|value| ClipboardRequest::Write(value.into()))
        );
        test.advance(Duration::from_millis(100));
    }
    test.advance(Duration::from_secs(1));
    send(&mut test, PointerPhase::Down, word);
    send(&mut test, PointerPhase::Up, word);
    assert_eq!(shortcut(&mut test, "c"), None);
}
