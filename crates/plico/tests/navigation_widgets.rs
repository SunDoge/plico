//! MyGO's breadcrumb path: links for the parents, plain text for the current
//! item, and the navigation landmark roles.
use plico::prelude::*;
use plico::{Engine, Entity, Kind, WidgetRole};

fn frame(engine: &mut Engine, view: impl FnOnce(&mut UiContext<'_>)) {
    engine.frame_declarations(view).unwrap();
}

fn walk(engine: &Engine, id: Entity, visit: &mut impl FnMut(Entity, plico::NodeRef<'_>)) {
    let node = engine.node(id).unwrap();
    let children = node.children.to_vec();
    visit(id, node);
    for child in children {
        walk(engine, child, visit);
    }
}

fn named(engine: &Engine, label: &str) -> Entity {
    let mut found = None;
    walk(engine, engine.root(), &mut |entity, node| {
        if node.text == label && found.is_none() {
            found = Some(entity);
        }
    });
    found.unwrap_or_else(|| panic!("no node named {label:?}"))
}

#[test]
fn breadcrumbs_link_the_parent_items_and_name_the_current_one() {
    let mut chosen = 3;
    let mut engine = Engine::default();
    let mut changed = false;
    frame(&mut engine, |cx| {
        changed = breadcrumbs(cx, &["Home", "Users", "ada", "Documents"], &mut chosen);
    });
    assert!(!changed);
    assert_eq!(
        engine.node(named(&engine, "Documents")).unwrap().kind,
        Kind::Text,
        "the last item is where the user is, not a link"
    );
    let mut navigation = 0;
    let mut links = 0;
    walk(
        &engine,
        engine.root(),
        &mut |_, node| match node.style.role {
            Some(WidgetRole::Navigation) => navigation += 1,
            Some(WidgetRole::Link) => links += 1,
            _ => {}
        },
    );
    assert_eq!(navigation, 1, "the row is one navigation landmark");
    assert_eq!(links, 3, "every item but the last is a link");

    engine.queue_click(named(&engine, "Users"));
    frame(&mut engine, |cx| {
        changed = breadcrumbs(cx, &["Home", "Users", "ada", "Documents"], &mut chosen);
    });
    assert_eq!(chosen, 1);
    assert!(changed, "clicking a parent reports the new choice");
    engine.queue_click(named(&engine, "Users"));
    frame(&mut engine, |cx| {
        changed = breadcrumbs(cx, &["Home", "Users", "ada", "Documents"], &mut chosen);
    });
    assert!(
        changed,
        "activating the same link still requests navigation"
    );
}

#[test]
fn shrinking_or_emptying_the_path_preserves_the_last_activation() {
    let mut chosen = usize::MAX;
    let mut engine = Engine::default();
    let path = ["Home", "Users", "Documents"];
    frame(&mut engine, |cx| {
        assert!(!breadcrumbs_named(cx, "Folders", &path, &mut chosen));
    });
    assert_eq!(chosen, usize::MAX);
    engine.queue_click(named(&engine, "Users"));
    frame(&mut engine, |cx| {
        assert!(breadcrumbs_named(cx, "Folders", &path, &mut chosen));
    });
    for path in [&path[..1], &[]] {
        frame(&mut engine, |cx| {
            assert!(!breadcrumbs_named(cx, "Folders", path, &mut chosen));
        });
        assert_eq!(chosen, 1);
        let mut landmarks = 0;
        let mut links = 0;
        walk(
            &engine,
            engine.root(),
            &mut |_, node| match node.style.role {
                Some(WidgetRole::Navigation) => landmarks += 1,
                Some(WidgetRole::Link) => links += 1,
                _ => {}
            },
        );
        assert_eq!(landmarks, 1);
        assert_eq!(links, path.len().saturating_sub(1));
    }
}

fn optional(engine: &Engine, label: &str) -> Option<Entity> {
    let mut found = None;
    walk(engine, engine.root(), &mut |entity, node| {
        if node.text == label && found.is_none() {
            found = Some(entity);
        }
    });
    found
}

#[test]
fn sidebar_sections_toggle_and_items_report_their_choice() {
    let mut open = true;
    let mut chosen = "inbox".to_string();
    let mut engine = Engine::default();
    let section = |cx: &mut UiContext, chosen: &mut String, open: &mut bool| {
        let _ = sidebar(cx).width(220.).height(320.)
            + |cx| {
                sidebar_section(cx, "Mailboxes", Some(open), |cx| {
                    if sidebar_item(cx, "Inbox", chosen == "inbox", None).clicked() {
                        *chosen = "inbox".into();
                    }
                    if sidebar_item(cx, "Sent", chosen == "sent", None).clicked() {
                        *chosen = "sent".into();
                    }
                });
            };
    };
    frame(&mut engine, |cx| {
        section(cx, &mut chosen, &mut open);
    });
    let inbox = named(&engine, "Inbox");
    assert_eq!(engine.node(inbox).unwrap().style.selected, Some(true));
    assert_eq!(
        engine.node(inbox).unwrap().style.role,
        Some(WidgetRole::TreeItem)
    );
    let mut trees = 0;
    walk(&engine, engine.root(), &mut |_, node| {
        if node.style.role == Some(WidgetRole::Tree) {
            trees += 1;
        }
    });
    assert_eq!(trees, 1, "the sidebar is the tree landmark");

    engine.queue_click(named(&engine, "Sent"));
    frame(&mut engine, |cx| {
        section(cx, &mut chosen, &mut open);
    });
    assert_eq!(chosen, "sent");

    engine.queue_click(named(&engine, "Mailboxes"));
    frame(&mut engine, |cx| {
        section(cx, &mut chosen, &mut open);
    });
    assert!(!open, "the section title toggles the disclosure");
    assert!(
        optional(&engine, "Inbox").is_none(),
        "closed sections unmount their items"
    );
    // The header and mounted content reflect the same input declaration.
    let header = engine.node(named(&engine, "Mailboxes")).unwrap();
    assert_eq!(header.style.expanded, Some(false));
}

#[test]
fn rejected_declarations_discard_only_their_own_host_requests() {
    let mut engine = Engine::default();
    engine.frame(|cx| cx.write_clipboard("previous")).unwrap();
    engine.request_open_url("https://example.com/previous");
    let result = engine.frame(|cx| {
        cx.write_clipboard("rejected");
        cx.open_url("https://example.com/rejected");
        row(cx).key("duplicate").end();
        row(cx).key("duplicate").end();
    });
    assert!(result.is_err());
    assert_eq!(
        engine.take_external_url().as_deref(),
        Some("https://example.com/previous")
    );
    assert_eq!(engine.take_clipboard_write().as_deref(), Some("previous"));
    assert!(engine.take_clipboard_write().is_none());
    assert!(engine.take_external_url().is_none());
}

#[test]
fn unsettled_views_do_not_dispatch_partial_host_requests() {
    struct Unstable;
    impl plico::View for Unstable {
        fn theme(&self) -> plico::Theme {
            plico::Theme::default()
        }

        fn show(&mut self, cx: &mut UiContext<'_>) {
            cx.write_clipboard("unsettled");
            cx.open_url("https://example.com/unsettled");
            cx.request_rebuild();
        }
    }

    let mut engine = Engine::default();
    assert!(matches!(
        engine.declare_until_settled(&mut Unstable),
        Err(plico::FrameError::DidNotSettle)
    ));
    assert!(engine.take_clipboard_write().is_none());
    assert!(engine.take_external_url().is_none());
}

#[test]
fn themed_disclosures_report_activation_and_publish_expansion_in_one_declaration() {
    for is_accordion in [false, true] {
        let mut engine = Engine::default();
        engine.set_display_preferences(DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
        let mut open = false;
        let declare = |cx: &mut UiContext, open: &mut bool| {
            if is_accordion {
                accordion_item_with_response(cx, "Details", open, |_| 42)
            } else {
                collapsible_with_response(cx, "Details", open, |_| 42)
            }
        };
        frame(&mut engine, |cx| {
            assert!(!declare(cx, &mut open).clicked());
        });
        let trigger = named(&engine, "Details");
        for expected in [true, false] {
            engine.queue_click(trigger);
            frame(&mut engine, |cx| {
                let result = declare(cx, &mut open);
                assert!(result.clicked());
                assert_eq!(result.inner, expected.then_some(42));
            });
            assert_eq!(open, expected);
            assert_eq!(engine.node(trigger).unwrap().style.expanded, Some(expected));
        }
    }
}

#[test]
fn history_menus_jump_to_the_chosen_entry_and_ignore_a_pruned_branch() {
    let mut engine = Engine::default();
    let mut router = Router::new(0u32);
    router.set_history_label(|route| format!("Folder {route}"));
    for i in 1..=20 {
        router.go(i);
        if i == 5 {
            router.set_title("My saved folder");
        }
    }
    let render = |engine: &mut Engine, router: &mut Router<u32>| {
        frame(engine, |cx| {
            back_button(cx, router);
            forward_button(cx, router);
        });
    };
    render(&mut engine, &mut router);
    let back = named(&engine, "Back");
    let forward = named(&engine, "Forward");
    engine.queue_secondary_click(back);
    render(&mut engine, &mut router);
    let menu = engine.take_context_menu_request().unwrap();
    assert_eq!(menu.owner, back);
    let entries: Vec<_> = menu
        .items
        .iter()
        .map(|item| item.as_command().unwrap())
        .collect();
    assert_eq!(entries.len(), 15);
    assert_eq!(entries[0].label, "Folder 19");
    assert_eq!(entries[14].label, "My saved folder");
    let select = |id: &str| plico::ContextMenuSelection {
        tag: None,
        item: None,
        command: id.to_owned(),
    };
    assert!(engine.complete_context_menu(back, select(entries[14].id)));
    render(&mut engine, &mut router);
    assert_eq!(router.current(), 5);
    assert_eq!(router.title(), Some("My saved folder"));
    engine.queue_secondary_click(forward);
    render(&mut engine, &mut router);
    let menu = engine.take_context_menu_request().unwrap();
    assert_eq!(menu.items[0].as_command().unwrap().label, "Folder 6");
    let stale = select(menu.items[1].as_command().unwrap().id);
    router.go(42);
    router.go(43);
    router.back();
    assert!(engine.complete_context_menu(forward, stale));
    render(&mut engine, &mut router);
    assert_eq!(router.current(), 42);
}
