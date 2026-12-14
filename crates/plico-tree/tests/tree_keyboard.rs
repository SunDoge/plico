#[path = "../../../tests/support/semantic.rs"]
mod semantic;
use semantic::node;

use std::time::Duration;

use plico::Direction;
use plico_renderer::{FrameSource, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester, prelude::*};

fn focus<V: TreeView>(ui: &mut TreeTester<V>, target: u64) {
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target })
    );
    ui.frame();
}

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
            Size::new(400., 300.),
        );
        let src = node(&ui, SemanticRole::TreeItem, "src").id;
        for target in [
            node(&ui, SemanticRole::Button, "Before").id,
            src,
            node(&ui, SemanticRole::Button, "After").id,
        ] {
            ui.press_key("Tab");
            assert_eq!(ui.semantics().focus, Some(target));
        }

        focus(&mut ui, src);
        ui.press_key(forward);
        assert!(ui.view().open);
        assert_eq!(ui.semantics().focus, Some(src));
        ui.press_key(forward);
        assert_eq!(
            ui.semantics().focus,
            Some(node(&ui, SemanticRole::TreeItem, "main.rs").id)
        );
        let main = node(&ui, SemanticRole::TreeItem, "main.rs").id;
        ui.press_key("Tab");
        assert_eq!(
            ui.semantics().focus,
            Some(node(&ui, SemanticRole::Button, "After").id)
        );
        ui.press_key("Tab");
        assert_eq!(
            ui.semantics().focus,
            Some(node(&ui, SemanticRole::Button, "Before").id)
        );
        ui.press_key("Tab");
        assert_eq!(ui.semantics().focus, Some(main));
        ui.press_key(back);
        assert_eq!(ui.semantics().focus, Some(src));
        ui.press_key(back);
        assert!(!ui.view().open);
        assert_eq!(ui.semantics().focus, Some(src));
        assert!(
            ui.semantics()
                .node_by_role(SemanticRole::TreeItem, "main.rs", None)
                .is_none()
        );
    }
}

#[test]
fn tree_navigation_clamps_and_prefix_search_wraps() {
    let mut ui = TreeTester::with_viewport(
        FileTree {
            open: true,
            direction: Direction::Ltr,
        },
        Size::new(400., 300.),
    );
    let src = node(&ui, SemanticRole::TreeItem, "src").id;
    focus(&mut ui, src);
    for (key, label) in [
        ("ArrowUp", "src"),
        ("End", "Cargo.toml"),
        ("ArrowDown", "Cargo.toml"),
        ("m", "main.rs"),
    ] {
        ui.press_key(key);
        assert_eq!(
            ui.semantics().focus,
            Some(node(&ui, SemanticRole::TreeItem, label).id)
        );
    }
    for (key, label) in [("c", "Cargo.toml"), ("l", "lib.rs")] {
        ui.advance(Duration::from_secs(2));
        ui.press_key(key);
        assert_eq!(
            ui.semantics().focus,
            Some(node(&ui, SemanticRole::TreeItem, label).id)
        );
    }
    ui.press_key("i");
    assert_eq!(
        ui.semantics().focus,
        Some(node(&ui, SemanticRole::TreeItem, "lib.rs").id)
    );
}

struct Mailboxes {
    selected: String,
    open: bool,
}

impl TreeView for Mailboxes {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            button("Before").show(ui);
            sidebar()
                .aria_label("Mailbox navigation")
                .size(220., 180.)
                .show(ui, |ui| {
                    sidebar_section("Mailboxes")
                        .disclosure(&mut self.open)
                        .show(ui, |ui| {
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
        Size::new(400., 300.),
    );
    let inbox = node(&ui, SemanticRole::TreeItem, "Inbox").id;
    let archive = node(&ui, SemanticRole::TreeItem, "Archive").id;
    let owner = node(&ui, SemanticRole::Tree, "Mailbox navigation").id;
    for target in [
        node(&ui, SemanticRole::Button, "Before").id,
        owner,
        node(&ui, SemanticRole::Button, "After").id,
    ] {
        ui.press_key("Tab");
        assert_eq!(ui.semantics().focus, Some(target));
    }

    focus(&mut ui, inbox);
    for (key, selected, active) in [("ArrowDown", "archive", archive), ("Home", "inbox", inbox)] {
        ui.press_key(key);
        assert_eq!(ui.view().selected, selected);
        assert_eq!(ui.semantics().focus, Some(owner));
        assert_eq!(
            node(&ui, SemanticRole::Tree, "Mailbox navigation").active_descendant,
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
        Size::new(400., 300.),
    );
    let prefs = plico::DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    };
    ui.source.tree.set_display_preferences(prefs);
    ui.frame();
    let inbox = node(&ui, SemanticRole::TreeItem, "Inbox");
    let [left, top, right, bottom] = inbox.bounds.map(f64::from);
    let bounds = Rect::new(left, top, right, bottom);
    let has_face = |ui: &TreeTester<Mailboxes>, token| {
        let color = resolve_color(ui.source.tree.theme(), token);
        ui.scene.flattened().commands.iter().any(|command| {
            matches!(command, PaintCommand::Fill { brush: Brush::Solid(fill), shape, transform, .. }
                if *fill == color && transform.transform_rect_bbox(shape.bounding_box()).contains(bounds.center()))
        })
    };
    assert!(has_face(&ui, Color::ControlPressed));
    focus(&mut ui, inbox.id);
    assert!(has_face(&ui, Color::Accent));
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Blur { target: inbox.id })
    );
    ui.frame();
    assert_eq!(ui.semantics().focus, None);
    assert!(has_face(&ui, Color::ControlPressed));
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
        assert_eq!(focused.raw(), node(&ui, SemanticRole::Button, label).id);
    }
}
