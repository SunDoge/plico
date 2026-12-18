use plico_renderer::{
    ClipboardRequest, FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton,
    PointerEvent, PointerPhase, PointerProperties, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};
use std::time::Duration;

#[derive(Default)]
struct Example {
    clicks: usize,
    updated: bool,
}

impl TreeView for Example {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().selectable(true).gap(10.).show(ui, |ui| {
            text(if self.updated {
                "Omega beta"
            } else {
                "Alpha beta"
            })
            .show(ui);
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

fn send<V: TreeView>(test: &mut TreeTester<V>, phase: PointerPhase, point: Point) {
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

#[test]
fn native_menu_preserves_an_existing_selection_and_rejects_stale_copy() {
    use plico_renderer::{
        EffectCompletion, EffectRequest, WindowMetrics,
        platform::{EffectPayload, EffectResult, EffectScope, initial_window_resource_key},
    };

    let mut test = TreeTester::with_viewport(Example::default(), Size::new(300., 200.));
    let window = initial_window_resource_key(7);
    test.source
        .handle_event(UiEvent::WindowMetrics(WindowMetrics {
            window_key: window,
            ..Default::default()
        }));
    let open = |test: &mut TreeTester<Example>, position: Point| -> EffectRequest {
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            test.source.dispatch(
                &mut test.text,
                UiEvent::Pointer(PointerEvent {
                    phase,
                    position,
                    button: Some(PointerButton::Secondary),
                    buttons: if phase == PointerPhase::Down { 2 } else { 0 },
                    modifiers: Modifiers::empty(),
                    properties: PointerProperties::default(),
                }),
            );
            if cfg!(target_os = "windows") && phase == PointerPhase::Down {
                assert!(test.source.take_effect().is_none());
            }
        }
        let effect = test.source.take_effect().unwrap();
        assert_eq!(effect.scope, EffectScope::Window(window));
        effect
    };
    let complete = |test: &mut TreeTester<Example>, request: EffectRequest, command: &str| {
        test.source.complete_effect(EffectCompletion {
            id: request.id,
            op: request.payload.op(),
            result: EffectResult::ContextMenuSelection(Some(command.into())),
        });
    };
    let copy_enabled = |request: &EffectRequest| {
        let EffectPayload::ContextMenuShow(menu) = &request.payload else {
            panic!("expected native context menu");
        };
        assert_eq!(menu.window_id, window);
        menu.items
            .iter()
            .filter_map(plico::ContextMenuItem::as_command)
            .find(|item| item.id == "copy")
            .unwrap()
            .enabled
    };

    let point = reference(&test, "Alpha beta", true);
    let word = Point {
        x: point.x + 8.,
        ..point
    };
    for _ in 0..2 {
        send(&mut test, PointerPhase::Down, word);
        send(&mut test, PointerPhase::Up, word);
    }
    let current = open(&mut test, word);
    assert!(copy_enabled(&current));
    test.source.handle_event(UiEvent::Focus(false));
    complete(&mut test, current, "copy");
    assert!(matches!(
        test.source.take_effect().unwrap().payload,
        EffectPayload::ClipboardWrite { text } if text == "Alpha"
    ));
    test.source.handle_event(UiEvent::Focus(true));

    let stale = open(&mut test, word);
    assert!(copy_enabled(&stale));
    test.source.update(|view| view.updated = true);
    test.frame();
    assert!(test.source.selected_text().is_none());
    // A fresh selection in the replaced document still cannot service the old menu.
    for _ in 0..2 {
        send(&mut test, PointerPhase::Down, word);
        send(&mut test, PointerPhase::Up, word);
    }
    assert_eq!(test.source.selected_text().as_deref(), Some("Omega"));
    assert_eq!(test.source.primary_selection().unwrap().1, "Omega");
    complete(&mut test, stale, "copy");
    assert!(test.source.take_effect().is_none());

    let other = reference(&test, "Cafe\u{301} · 👩‍💻", false);
    let menu = open(&mut test, other);
    assert!(!copy_enabled(&menu));
    assert!(test.source.selected_text().is_none());
    complete(&mut test, menu, "selectAll");
    assert_eq!(
        test.source.selected_text().as_deref(),
        Some("Omega beta\nCafe\u{301} · 👩‍💻")
    );

    test.source.dispatch(
        &mut test.text,
        UiEvent::Key(KeyEvent::logical(
            KeyPhase::Down,
            "ContextMenu",
            Modifiers::empty(),
        )),
    );
    let keyboard = test.source.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = keyboard.payload else {
        panic!("expected keyboard menu");
    };
    assert_eq!(menu.keyboard_focus, Some(plico::MenuKeyboardFocus::First));
}

#[test]
fn stationary_edge_drag_scrolls_and_retargets_without_redeclaring_the_page() {
    use plico_tree::widgets::ScrollWidget;

    #[derive(Default)]
    struct Document(usize);
    impl TreeView for Document {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.0 += 1;
            column().align(Align::Start).show(ui, |ui| {
                scroll().size(240., 120.).show(ui, |ui| {
                    column().selectable(true).show(ui, |ui| {
                        for index in 0..50 {
                            column().key(index).height(26.).width_full().show(ui, |ui| {
                                fmt!("Paragraph {index}").show(ui);
                            });
                        }
                    });
                });
            });
        }
    }

    let mut test = TreeTester::with_viewport(Document::default(), Size::new(300., 200.));
    let edge = Point { x: 70., y: 119. };
    send(&mut test, PointerPhase::Down, Point { x: 8., y: 9. });
    send(&mut test, PointerPhase::Move, edge);
    let before = test.source.selected_text().unwrap();
    let calls = test.view().0;
    assert!(test.frame_pending());
    for _ in 0..10 {
        test.advance(Duration::from_millis(16));
    }
    let id = test
        .source
        .tree
        .find_widget::<ScrollWidget>(|_| true)
        .unwrap();
    let offset = |test: &TreeTester<Document>| {
        test.source
            .tree
            .mounted_widget(id)
            .unwrap()
            .as_any()
            .downcast_ref::<ScrollWidget>()
            .unwrap()
            .offset()
    };
    let at = offset(&test);
    assert!(at > 100.);
    assert!(test.source.selected_text().unwrap().len() > before.len());
    assert_eq!(test.view().0, calls);
    assert!(test.settle_for(150, Duration::from_millis(16)));
    let end = offset(&test);
    assert!(end > at);
    assert_eq!(test.view().0, calls);
    send(&mut test, PointerPhase::Up, edge);
    assert!(!test.frame_pending());
    test.advance(Duration::from_millis(16));
    assert_eq!(offset(&test), end);
}
