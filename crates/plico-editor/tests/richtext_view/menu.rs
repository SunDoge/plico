use super::*;

#[test]
fn hosted_rich_text_menu_routes_to_its_window_and_applies_current_edit_commands() {
    use plico_renderer::{
        Point, PointerButton, PointerPhase, WindowMetrics,
        platform::{
            ClipboardContent, ContextMenuItem, EffectPayload, EffectResult, EffectScope,
            MenuPosition, effect::MenuKeyboardFocus, initial_window_resource_key,
        },
    };

    let document = Document::new(Text::new("alpha beta").format(0..5, |a| a.weight = 700));
    let mut host = host(RichTextEditor::new(document.clone()));
    let owner = initial_window_resource_key(2);
    host.handle_event(UiEvent::WindowMetrics(WindowMetrics {
        window_key: owner,
        ..Default::default()
    }));
    let mut frames = EditorFrames::new(&mut host, 260);
    frames.draw(&mut host);
    focus_note(&mut host);
    let mut caret_position = |host: &mut TreeSource<Host>, offset| {
        document.set_selection(offset, offset);
        host.update(|view| view.revision += 1);
        frames.draw(host);
        let [x, y, _, bottom] = host.ime_state().unwrap().cursor_area;
        Point {
            x,
            y: (y + bottom) * 0.5,
        }
    };
    let inside = caret_position(&mut host, 2);
    let outside = caret_position(&mut host, 8);
    let click = |point| {
        UiEvent::mouse(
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
    host.complete_effect(request.reply(EffectResult::ContextMenuSelection(Some("cut".into()))));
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
    host.complete_effect(request.reply(EffectResult::ContextMenuSelection(Some("paste".into()))));
    let request = host.take_effect().unwrap();
    assert!(matches!(
        request.payload,
        EffectPayload::ClipboardReadFormats { .. }
    ));
    host.complete_effect(
        request.reply(EffectResult::ClipboardContent(ClipboardContent {
            text: Some("!".into()),
            ..Default::default()
        })),
    );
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
    host.complete_effect(
        request.reply(EffectResult::ContextMenuSelection(Some("selectAll".into()))),
    );
    assert_eq!(document.selection(), [1, 1]);
}

#[test]
fn hosted_edit_menu_follows_the_slot_catalog_when_the_language_changes() {
    use plico::{CalendarDate, Direction, Localizer};
    use plico_renderer::platform::{ContextMenuItem, EffectPayload, EffectResult};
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
    let mut frames = EditorFrames::new(&mut host, 260);
    for (localized, copy, select_all) in [
        (false, "Copy", "Select All"),
        (true, "نسخ", "تحديد الكل"),
        (false, "Copy", "Select All"),
    ] {
        host.update(|view| view.localized = localized);
        frames.draw(&mut host);
        focus_note(&mut host);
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
        host.complete_effect(
            request.reply(EffectResult::ContextMenuSelection(Some("copy".into()))),
        );
        let EffectPayload::ClipboardWriteContent(content) = host.take_effect().unwrap().payload
        else {
            panic!("expected the localized Copy item to write to the clipboard");
        };
        assert_eq!(content.text.as_deref(), Some("Alpha"));
    }
}
