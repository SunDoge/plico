use plico_tree::testing::prelude::*;

struct FileTree {
    open: bool,
    direction: Direction,
}

impl TreeView for FileTree {
    fn show(&mut self, ui: &mut Ui<'_>) {
        ui.provide(self.direction, |ui| {
            column().show(ui, |ui| {
                button("Before").show(ui);
                tree(ui, |ui| {
                    tree_item(ui, "src", true, Some(&mut self.open), 0, |ui| {
                        tree_item(ui, "main.rs", false, None, 1, |_| {});
                        tree_item(ui, "lib.rs", false, None, 1, |_| {});
                    });
                    tree_item(ui, "Cargo.toml", false, None, 0, |_| {});
                });
                button("After").show(ui);
            });
        });
    }
}

#[test]
fn tree_is_one_tab_stop_and_arrows_follow_visible_parent_child_order() {
    for (direction, forward, back) in [
        (Direction::Ltr, "ArrowRight", "ArrowLeft"),
        (Direction::Rtl, "ArrowLeft", "ArrowRight"),
    ] {
        let mut ui = TreeTester::with_viewport(
            FileTree {
                open: false,
                direction,
            },
            (400., 300.),
        );
        let src = ui.node_id(SemanticRole::TreeItem, "src");
        for target in [
            ui.node_id(SemanticRole::Button, "Before"),
            src,
            ui.node_id(SemanticRole::Button, "After"),
        ] {
            ui.press_key("Tab");
            ui.assert_focused(target);
        }

        ui.focus(src);
        ui.press_key(forward);
        assert!(ui.view().open);
        ui.assert_focused(src);
        ui.press_key(forward);
        ui.assert_focused(ui.node_id(SemanticRole::TreeItem, "main.rs"));
        let main = ui.node_id(SemanticRole::TreeItem, "main.rs");
        ui.press_key("Tab");
        ui.assert_focused(ui.node_id(SemanticRole::Button, "After"));
        ui.press_key("Tab");
        ui.assert_focused(ui.node_id(SemanticRole::Button, "Before"));
        ui.press_key("Tab");
        ui.assert_focused(main);
        ui.press_key(back);
        ui.assert_focused(src);
        ui.press_key(back);
        assert!(!ui.view().open);
        ui.assert_focused(src);
        ui.semantics()
            .expect_absent(SemanticRole::TreeItem, "main.rs");
    }
}

#[test]
fn tree_navigation_clamps_and_prefix_search_wraps() {
    let mut ui = TreeTester::with_viewport(
        FileTree {
            open: true,
            direction: Direction::Ltr,
        },
        (400., 300.),
    );
    let src = ui.node_id(SemanticRole::TreeItem, "src");
    ui.focus(src);
    for (key, label) in [
        ("ArrowUp", "src"),
        ("End", "Cargo.toml"),
        ("ArrowDown", "Cargo.toml"),
        ("m", "main.rs"),
    ] {
        ui.press_key(key);
        ui.assert_focused(ui.node_id(SemanticRole::TreeItem, label));
    }
    for (key, label) in [("c", "Cargo.toml"), ("l", "lib.rs")] {
        ui.advance(Duration::from_secs(2));
        ui.press_key(key);
        ui.assert_focused(ui.node_id(SemanticRole::TreeItem, label));
    }
    ui.press_key("i");
    ui.assert_focused(ui.node_id(SemanticRole::TreeItem, "lib.rs"));
}

struct Mailboxes {
    selected: String,
    open: bool,
}

impl TreeView for Mailboxes {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            button("Before").show(ui);
            sidebar().aria_label("Mailbox navigation").size(220., 180.).show(ui, |ui| {
                sidebar_section("Mailboxes").disclosure(&mut self.open).show(ui, |ui| {
                    sidebar_choice("inbox", &mut self.selected, "Inbox").show(ui);
                    sidebar_choice("archive", &mut self.selected, "Archive").show(ui);
                });
            });
            button("After").show(ui);
        });
    }
}

#[test]
fn sidebar_owns_one_tab_stop_and_exposes_the_active_row() {
    let mut ui = TreeTester::with_viewport(
        Mailboxes {
            selected: "inbox".into(),
            open: true,
        },
        (400., 300.),
    );
    let inbox = ui.node_id(SemanticRole::TreeItem, "Inbox");
    let archive = ui.node_id(SemanticRole::TreeItem, "Archive");
    let owner = ui.node_id(SemanticRole::Tree, "Mailbox navigation");
    for target in [
        ui.node_id(SemanticRole::Button, "Before"),
        owner,
        ui.node_id(SemanticRole::Button, "After"),
    ] {
        ui.press_key("Tab");
        ui.assert_focused(target);
    }

    ui.focus(inbox);
    for (key, selected, active) in [("ArrowDown", "archive", archive), ("Home", "inbox", inbox)] {
        ui.press_key(key);
        assert_eq!(ui.view().selected, selected);
        ui.assert_focused(owner);
        assert_eq!(
            ui.node(SemanticRole::Tree, "Mailbox navigation")
                .active_descendant,
            Some(active)
        );
    }
}

#[test]
fn sidebar_selection_follows_its_focus_scope_without_application_focus_state() {
    use kurbo::{Rect, Shape};
    use peniko::Brush;
    use plico_renderer::PaintCommand;
    use plico_tree::style::resolve_color;

    let mut ui = TreeTester::with_viewport(
        Mailboxes {
            selected: "inbox".into(),
            open: true,
        },
        (400., 300.),
    );
    let prefs = DisplayPreferences::REDUCED_MOTION;
    ui.source.tree.set_display_preferences(prefs);
    ui.frame();
    let inbox = ui.node(SemanticRole::TreeItem, "Inbox");
    let [left, top, right, bottom] = inbox.bounds.map(f64::from);
    let bounds = Rect::new(left, top, right, bottom);
    let has_face = |ui: &TreeTester<Mailboxes>, token| {
        let color = resolve_color(ui.source.tree.theme(), token);
        ui.scene.any_command(|command| {
            matches!(command, PaintCommand::Fill { brush: Brush::Solid(fill), shape, transform, .. }
                if *fill == color && transform.transform_rect_bbox(shape.bounding_box()).contains(bounds.center()))
        })
    };
    assert!(has_face(&ui, Color::Selection));
    ui.focus(inbox.id);
    assert!(has_face(&ui, Color::Accent));
    ui.perform_action(SemanticAction::Blur { target: inbox.id });
    assert_eq!(ui.semantics().focus, None);
    assert!(has_face(&ui, Color::Selection));
    assert_eq!(ui.view().selected, "inbox");
}

struct SpatialGrid;
impl TreeView for SpatialGrid {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            row().show(ui, |ui| {
                button("A").show(ui);
                button("B").show(ui);
            });
            row().show(ui, |ui| {
                button("C").show(ui);
                button("D").show(ui);
            });
        });
    }
}

#[test]
fn spatial_focus_is_opt_in_and_follows_rows_without_wrapping() {
    let mut ui = TreeTester::new(SpatialGrid);
    ui.press_key("ArrowRight");
    assert!(ui.source.focused().is_none());
    ui.source.tree.set_spatial_focus(true);
    for (arrow, label) in [
        ("ArrowRight", "A"),
        ("ArrowRight", "B"),
        ("ArrowRight", "B"),
        ("ArrowDown", "D"),
        ("ArrowLeft", "C"),
        ("ArrowUp", "A"),
    ] {
        ui.press_key(arrow);
        let focused = ui.source.focused().unwrap();
        assert_eq!(focused.raw(), ui.node_id(SemanticRole::Button, label));
    }
}
