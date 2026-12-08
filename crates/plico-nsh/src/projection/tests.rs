use super::{Adapter, ButtonWidget, Error, NodeId, TextWidget, Tree};
use plico_tree::prelude::*;

#[derive(Default)]
struct Counter {
    count: u32,
    extra: bool,
    disabled: bool,
    rows: Vec<u64>,
}

impl TreeView for Counter {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(24.).gap(14.).width_full().show(ui, |ui| {
            text(format!("Count: {}", self.count)).show(ui);
            if button("Increment")
                .primary()
                .disabled(self.disabled)
                .show(ui)
                .clicked()
            {
                self.count += 1;
            }
            if self.extra && button("Extra action").show(ui).clicked() {
                self.count += 10;
            }
            button_base(if self.disabled {
                "Enable increment"
            } else {
                "Disable increment"
            })
            .show_children(ui, |ui| {
                text(if self.disabled {
                    "Enable increment"
                } else {
                    "Disable increment"
                })
                .show(ui);
            });
            row().show(ui, |ui| {
                for id in &self.rows {
                    text(format!("Item {id}")).key(*id).show(ui);
                }
            });
        });
    }
}

fn find(tree: &Tree, name: &str) -> NodeId {
    fn visit(tree: &Tree, id: NodeId, name: &str) -> Option<NodeId> {
        let widget = tree.mounted_widget(id)?.as_any();
        if widget
            .downcast_ref::<TextWidget>()
            .is_some_and(|w| w.content == name)
            || widget
                .downcast_ref::<ButtonWidget>()
                .is_some_and(|w| w.label == name)
        {
            return Some(id);
        }
        tree.mounted_children(id)
            .find_map(|child| visit(tree, child, name))
    }
    visit(tree, tree.root(), name).expect("declared widget")
}

fn frame(tree: &mut Tree, app: &mut Counter, adapter: &Adapter) {
    assert_eq!(tree.declare(|ui| app.show(ui)).duplicate_keys, 0);
    adapter.project(tree).unwrap();
}

#[test]
fn click_round_trip_preserves_keys_and_ignores_stale_or_disabled_buttons() {
    let mut tree = Tree::new();
    let mut app = Counter {
        rows: vec![1, 2],
        ..Counter::default()
    };
    let adapter = Adapter::default();
    frame(&mut tree, &mut app, &adapter);
    let increment = find(&tree, "Increment");
    let toggle = find(&tree, "Disable increment");
    let label = tree.mounted_children(toggle).next().unwrap();
    let item = find(&tree, "Item 1");

    for expected in 1..=3 {
        adapter.send_click(increment);
        assert_eq!(adapter.dispatch(&mut tree), 1);
        frame(&mut tree, &mut app, &adapter);
        assert_eq!(app.count, expected);
        assert_eq!(find(&tree, "Increment"), increment);
    }

    app.extra = true;
    app.rows.reverse();
    frame(&mut tree, &mut app, &adapter);
    assert_eq!(find(&tree, "Item 1"), item);
    let extra = find(&tree, "Extra action");
    adapter.send_click(extra);
    app.extra = false;
    frame(&mut tree, &mut app, &adapter);
    app.extra = true;
    frame(&mut tree, &mut app, &adapter);
    assert_ne!(find(&tree, "Extra action"), extra);
    assert_eq!(adapter.dispatch(&mut tree), 0);

    app.disabled = true;
    frame(&mut tree, &mut app, &adapter);
    assert_eq!(find(&tree, "Enable increment"), toggle);
    assert_eq!(tree.mounted_children(toggle).next(), Some(label));
    let updated = tree
        .mounted_widget(label)
        .unwrap()
        .as_any()
        .downcast_ref::<TextWidget>()
        .unwrap();
    assert_eq!(updated.content, "Enable increment");
    adapter.send_click(increment);
    assert_eq!(adapter.dispatch(&mut tree), 0);
    assert_eq!(adapter.pending_events(), 0);
}

#[test]
fn unsupported_controls_fail_instead_of_becoming_containers() {
    let mut tree = Tree::new();
    tree.declare(|ui| {
        checkbox("Unsupported", &mut false).show(ui);
    });
    let node = tree.mounted_children(tree.root()).next().unwrap();
    assert!(matches!(
        Adapter::default().project(&tree),
        Err(Error::UnsupportedWidget { node: found, .. }) if found == node
    ));
}

#[test]
fn memoized_siblings_keep_their_mounts_across_redeclaration() {
    let mut tree = Tree::new();
    let adapter = Adapter::default();
    let declare = |tree: &mut Tree, footer| {
        tree.declare(|ui| {
            ui.memo((), |ui| {
                text("First").show(ui);
                text("Second").show(ui);
            });
            text(footer).show(ui);
        });
        adapter.project(tree).unwrap();
    };
    declare(&mut tree, "Initial");
    let initial = (find(&tree, "First"), find(&tree, "Second"));
    assert_ne!(initial.0, initial.1);
    declare(&mut tree, "Changed");
    assert_eq!((find(&tree, "First"), find(&tree, "Second")), initial);
}
