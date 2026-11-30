use plico::prelude::*;
use plico::{KeyEvent, KeyLocation, KeyPhase, Modifiers};
use plico_renderer::SemanticRole;
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};

struct FindDemo {
    open: bool,
    query: String,
    current: usize,
    moves: usize,
}

impl HostView for FindDemo {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        if find_bar(cx, &mut self.open, &mut self.query, 3, &mut self.current).changed() {
            self.moves += 1;
        }
        button(cx).text("Document");
    }
}

fn key(key: &str, modifiers: Modifiers) -> Command {
    Command::KeyEvent {
        event: KeyEvent {
            phase: KeyPhase::Down,
            key: key.into(),
            key_without_modifiers: key.into(),
            code: if key.eq_ignore_ascii_case("g") {
                "KeyG".into()
            } else {
                key.into()
            },
            text: None,
            text_with_all_modifiers: None,
            location: KeyLocation::Standard,
            modifiers,
            repeat: false,
            synthetic: false,
        },
    }
}

#[test]
fn find_bar_selects_the_old_query_and_routes_native_find_shortcuts() {
    let mut ui = Tester::new(
        FindDemo {
            open: true,
            query: "old query".into(),
            current: 0,
            moves: 0,
        },
        640,
        120,
    )
    .unwrap();

    ui.execute(Command::Text { text: "new".into() }).unwrap();
    assert_eq!(ui.view().query, "new", "opening selects the old query");
    assert!(
        ui.snapshot().exposed_nodes().iter().any(|node| {
            node.role.as_str() == "status" && node.label.as_deref() == Some("1 of 3")
        }),
        "the changing match count is a live status"
    );

    ui.execute(Command::Key {
        key: "Enter".into(),
    })
    .unwrap();
    assert_eq!(ui.view().current, 1);
    ui.execute(key("Enter", Modifiers::SHIFT)).unwrap();
    assert_eq!(ui.view().current, 0);

    let (native_key, native_modifiers, wrong_key, wrong_modifiers) = if cfg!(target_os = "macos") {
        ("g", Modifiers::META, "F3", Modifiers::empty())
    } else {
        ("F3", Modifiers::empty(), "g", Modifiers::CONTROL)
    };
    ui.execute(key(wrong_key, wrong_modifiers)).unwrap();
    assert_eq!(ui.view().current, 0);

    let document = ui.get_by_role(SemanticRole::Button, "Document").unwrap();
    ui.click("Document").unwrap();
    ui.execute(key(native_key, native_modifiers)).unwrap();
    assert_eq!(ui.view().current, 1);
    assert_eq!(ui.snapshot().focus, Some(document.id));
    ui.execute(key(native_key, native_modifiers | Modifiers::SHIFT))
        .unwrap();
    assert_eq!(ui.view().current, 0);
    assert_eq!(ui.view().moves, 4);

    ui.click("Find").unwrap();
    ui.execute(key("Escape", Modifiers::empty())).unwrap();
    assert!(!ui.view().open);
    assert_eq!(ui.view().query, "new", "Escape preserves the find query");
    ui.execute(key(native_key, native_modifiers)).unwrap();
    assert_eq!(ui.view().moves, 4);
}

#[test]
fn button_navigation_publishes_the_new_status_without_an_extra_event() {
    let mut ui = Tester::new(
        FindDemo {
            open: true,
            query: "needle".into(),
            current: 2,
            moves: 0,
        },
        640,
        120,
    )
    .unwrap();
    ui.click("Next match").unwrap();
    assert_eq!(ui.view().current, 0);
    ui.get_by_role(SemanticRole::Status, "1 of 3").unwrap();
    ui.click("Previous match").unwrap();
    assert_eq!(ui.view().current, 2);
    ui.get_by_role(SemanticRole::Status, "3 of 3").unwrap();
    assert_eq!(ui.view().moves, 2);
}

#[test]
fn opening_find_from_sidebar_focus_replaces_the_previous_query() {
    struct Document {
        query: String,
        open: bool,
    }
    impl HostView for Document {
        fn show(&mut self, cx: &mut UiContext) {
            sidebar(cx).height(80.).children(|cx| {
                sidebar_item(cx, "Inbox", true, None);
            });
            find_bar(cx, &mut self.open, &mut self.query, 1, &mut 0);
        }
    }
    let mut ui = Tester::new(
        Document {
            query: "old".into(),
            open: false,
        },
        640,
        250,
    )
    .unwrap();
    ui.click("Inbox").unwrap();
    ui.update_view(|app| app.open = true).unwrap();
    let find = ui.get_by_role(SemanticRole::TextInput, "Find").unwrap();
    assert_eq!(ui.snapshot().focus, Some(find.id));
    ui.type_text("new").unwrap();
    assert_eq!(ui.view().query, "new");
}
