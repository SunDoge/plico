use plico::{prelude::*, widgets::inspector};
use plico_renderer::SemanticRole;
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct Inspected {
    open: bool,
    count: usize,
}

impl HostView for Inspected {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        inspector(cx, self.open, |cx| {
            if button(cx).text("Increment").clicked() {
                self.count += 1;
            }
            if self.count == 0 {
                text(cx, "Before");
            } else {
                text(cx, "After");
            }
        });
    }
}

#[test]
fn dock_inspects_the_same_content_across_toggles_and_updates_on_input() {
    let mut ui = Tester::new(Inspected::default(), 700, 350).unwrap();
    let id = ui
        .get_by_role(SemanticRole::Button, "Increment")
        .unwrap()
        .id;
    assert!(!ui.has_text("Elements"));
    ui.update_view(|view| view.open = true).unwrap();
    let row = ui
        .get_by_role(SemanticRole::TreeItem, "<Text>Before")
        .unwrap();
    let heading = ui.get_by_role(SemanticRole::Label, "Elements").unwrap();
    assert!((heading.bounds[1] - 8.).abs() <= 1., "{:?}", heading.bounds);
    assert!(row.bounds[0] >= 280., "{:?}", row.bounds);
    let tree = ui.get_by_role(SemanticRole::Tree, "Elements").unwrap();
    assert!((tree.bounds[0] - 288.).abs() <= 1., "{:?}", tree.bounds);
    ui.click("<Text>Before").unwrap();
    assert!(ui.has_text("Direction"));
    ui.click("Increment").unwrap();
    assert_eq!(ui.view().count, 1);
    assert!(
        ui.get_by_role(SemanticRole::TreeItem, "<Text>After")
            .is_ok()
    );
    assert!(
        ui.get_by_role(SemanticRole::TreeItem, "<Text>Before")
            .is_err()
    );
    ui.update_view(|view| view.open = false).unwrap();
    assert!(!ui.has_text("Elements"));
    assert_eq!(
        ui.get_by_role(SemanticRole::Button, "Increment")
            .unwrap()
            .id,
        id
    );
}

#[test]
fn path_selects_the_exact_ancestor_and_reopens_the_tree_to_it() {
    use plico_runtime::testing::Command;
    struct Nested;
    impl HostView for Nested {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            inspector(cx, true, |cx| {
                row(cx).key("outer").children(|cx| {
                    row(cx).key("inner").children(|cx| {
                        text(cx, "Leaf");
                    });
                });
            });
        }
    }
    let mut ui = Tester::new(Nested, 300, 460).unwrap();
    ui.click("<Text>Leaf").unwrap();
    let path = ui
        .get_by_role(SemanticRole::Navigation, "Element path")
        .unwrap();
    let path_labels = |ui: &Tester<Nested>| {
        ui.snapshot()
            .nodes
            .into_iter()
            .filter(|node| node.role == SemanticRole::Button)
            .filter_map(|node| node.label)
            .filter(|label| matches!(label.as_str(), "Root" | "Row" | "Text"))
            .collect::<Vec<_>>()
    };
    assert_eq!(path_labels(&ui), ["Root", "Row", "Row", "Text"]);
    // The full path is wider than the dock. Its selected end is visible.
    let current = ui.get_by_role(SemanticRole::Button, "Text").unwrap();
    assert!(current.bounds[2] <= path.bounds[2] + 1.);
    assert!(ui.layout_snapshot().iter().any(|n| n.scroll.offset[0] > 0.));
    ui.execute(Command::SetExpanded {
        label: "<Row key=\"inner\">".into(),
        expanded: false,
    })
    .unwrap();
    ui.execute(Command::SetExpanded {
        label: "<Root>".into(),
        expanded: false,
    })
    .unwrap();
    assert!(
        ui.get_by_role(SemanticRole::TreeItem, "<Text>Leaf")
            .is_err()
    );
    ui.execute(Command::Click {
        role: "button".into(),
        label: "Row".into(),
        occurrence: Some(1),
    })
    .unwrap();
    let inner = ui
        .get_by_role(SemanticRole::TreeItem, "<Row key=\"inner\">")
        .unwrap();
    assert_eq!(inner.states.selected, Some(true));
    assert_eq!(
        inner.states.expanded,
        Some(false),
        "revealing an ancestor preserves its own disclosure state"
    );
    assert_eq!(path_labels(&ui), ["Root", "Row", "Row"]);
    ui.execute(Command::Click {
        role: "button".into(),
        label: "Root".into(),
        occurrence: None,
    })
    .unwrap();
    assert_eq!(
        ui.get_by_role(SemanticRole::TreeItem, "<Root>")
            .unwrap()
            .states
            .selected,
        Some(true)
    );
    assert_eq!(path_labels(&ui), ["Root"]);
}
