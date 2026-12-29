use plico_renderer::ClipboardRequest;
use plico_tree::testing::prelude::*;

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
            button("Excluded button")
                .on_click(|| self.clicks += 1)
                .show(ui);
            text("Cafe\u{301} · 👩‍💻").show(ui);
            column()
                .selectable(true)
                .child(text("An independent section"))
                .show(ui);
        });
    }
}

fn shortcut(test: &mut TreeTester<Example>, key: &str) -> Option<ClipboardRequest> {
    let modifiers = Modifiers::PRIMARY;
    test.dispatch_without_frame(UiEvent::key_down(key, modifiers))
        .clipboard
}

fn reference(test: &TreeTester<Example>, label: &str, start: bool) -> Point {
    let [left, top, right, bottom] = test.expect(label).bounds;
    Point::new(
        f64::from(if start { left + 1. } else { right - 1. }),
        f64::from((top + bottom) * 0.5),
    )
}

#[test]
fn drag_and_copy_cross_paragraphs_without_including_controls_or_nested_scopes() {
    let mut test = TreeTester::with_viewport(Example::default(), (300., 200.));
    let start = reference(&test, "Alpha beta", true);
    let end = reference(&test, "Cafe\u{301} · 👩‍💻", false);
    test.drag(start, end);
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
    let mut test = TreeTester::with_viewport(Example::default(), (300., 200.));
    let first = reference(&test, "Alpha beta", true);
    let word = Point {
        x: first.x + 8.,
        ..first
    };
    test.drag_phase(PointerPhase::Move, word);
    assert_eq!(test.source.pointer_cursor(), CursorStyle::Text);
    for expected in [None, Some("Alpha"), Some("Alpha beta")] {
        test.drag_phase(PointerPhase::Down, word);
        test.drag_phase(PointerPhase::Up, word);
        assert_eq!(
            shortcut(&mut test, "c"),
            expected.map(|value| ClipboardRequest::Write(value.into()))
        );
        test.advance(Duration::from_millis(100));
    }
    test.advance(Duration::from_secs(1));
    test.drag_phase(PointerPhase::Down, word);
    test.drag_phase(PointerPhase::Up, word);
    assert_eq!(shortcut(&mut test, "c"), None);
}

#[test]
fn native_menu_preserves_an_existing_selection_and_rejects_stale_copy() {
    use plico_renderer::{
        EffectRequest, WindowMetrics,
        platform::{EffectPayload, EffectResult, EffectScope, initial_window_resource_key},
    };

    let mut test = TreeTester::with_viewport(Example::default(), (300., 200.));
    let window = initial_window_resource_key(7);
    test.handle_event(UiEvent::WindowMetrics(WindowMetrics {
        window_key: window,
        ..Default::default()
    }));
    let open = |test: &mut TreeTester<Example>, position: Point| -> EffectRequest {
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            test.dispatch_without_frame(PointerButton::Secondary.at(phase, position));
            if cfg!(target_os = "windows") && phase == PointerPhase::Down {
                assert!(test.source.take_effect().is_none());
            }
        }
        let effect = test.source.take_effect().unwrap();
        assert_eq!(effect.scope, EffectScope::Window(window));
        effect
    };
    let complete = |test: &mut TreeTester<Example>, request: EffectRequest, command: &str| {
        test.source.complete_effect(
            request.reply(EffectResult::ContextMenuSelection(Some(command.into()))),
        );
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
        test.drag_phase(PointerPhase::Down, word);
        test.drag_phase(PointerPhase::Up, word);
    }
    let current = open(&mut test, word);
    assert!(copy_enabled(&current));
    test.handle_event(UiEvent::Focus(false));
    complete(&mut test, current, "copy");
    std::assert_matches!(
        test.source.take_effect().unwrap().payload,
        EffectPayload::ClipboardWrite { text } if text == "Alpha"
    );
    test.handle_event(UiEvent::Focus(true));

    let stale = open(&mut test, word);
    assert!(copy_enabled(&stale));
    test.update(|view| view.updated = true);
    assert!(test.source.selected_text().is_none());
    // A fresh selection in the replaced document still cannot service the old menu.
    for _ in 0..2 {
        test.drag_phase(PointerPhase::Down, word);
        test.drag_phase(PointerPhase::Up, word);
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

    test.dispatch_without_frame(UiEvent::key_down("ContextMenu", Modifiers::empty()));
    let keyboard = test.source.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = keyboard.payload else {
        panic!("expected keyboard menu");
    };
    assert_eq!(menu.keyboard_focus, Some(plico::MenuKeyboardFocus::First));
}

#[test]
fn stationary_edge_drag_scrolls_and_retargets_without_redeclaring_the_page() {
    use plico_tree::widgets::ScrollWidget;

    fn draw_document(builds: &mut usize, ui: &mut Ui<'_>) {
        *builds += 1;
        column().align(Align::Start).show(ui, |ui| {
            scroll().size(240., 120.).show(ui, |ui| {
                column().selectable(true).show(ui, |ui| {
                    for index in 0..50 {
                        column()
                            .key(index)
                            .size(FULL, 26.)
                            .child(fmt!("Paragraph {index}"))
                            .show(ui);
                    }
                });
            });
        });
    }

    let mut test = TreeTester::render_with((300., 200.), 0_usize, draw_document);
    let edge = Point::new(70., 119.);
    test.drag_phase(PointerPhase::Down, Point::new(8., 9.));
    test.drag_phase(PointerPhase::Move, edge);
    let before = test.source.selected_text().unwrap();
    let calls = test.view().model;
    assert!(test.frame_pending());
    for _ in 0..10 {
        test.advance(Duration::from_millis(16));
    }
    let id = test
        .source
        .tree
        .find_widget::<ScrollWidget>(|_| true)
        .unwrap();
    let offset = |test: &TreeTester<TestState<usize>>| {
        test.source
            .tree
            .get_widget::<ScrollWidget>(id)
            .unwrap()
            .offset()
    };
    let at = offset(&test);
    assert!(at > 100.);
    assert!(test.source.selected_text().unwrap().len() > before.len());
    assert_eq!(test.view().model, calls);
    assert!(test.settle_for(150, Duration::from_millis(16)));
    let end = offset(&test);
    assert!(end > at);
    assert_eq!(test.view().model, calls);
    test.drag_phase(PointerPhase::Up, edge);
    assert!(!test.frame_pending());
    test.advance(Duration::from_millis(16));
    assert_eq!(offset(&test), end);
}
