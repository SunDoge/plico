use plico::Direction;
use plico_renderer::{SemanticCurrent, SemanticRole};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Trail {
    choice: Option<usize>,
}

impl TreeView for Trail {
    fn show(&mut self, ui: &mut Ui<'_>) {
        ui.provide(Direction::Rtl, |ui| {
            if let Some(index) = breadcrumbs(&["Workspace", "Projects", "Plico"])
                .aria_label("Location")
                .show(ui)
            {
                self.choice = Some(index);
            }
        });
    }
}

#[test]
fn rtl_breadcrumb_preserves_logical_order_and_exposes_the_current_page() {
    let mut tester = TreeTester::with_viewport(Trail::default(), Size::new(260., 150.));
    let snapshot = tester.semantics();
    let node = |role, label| snapshot.node_by_role(role, label, None).unwrap();
    let current = node(SemanticRole::Label, "Plico");
    let root = node(SemanticRole::Link, "Workspace");
    let parent = node(SemanticRole::Link, "Projects");
    assert_eq!(current.states.current, Some(SemanticCurrent::Page));
    assert!(root.bounds[0] > parent.bounds[0] && parent.bounds[0] > current.bounds[0]);
    tester.press_key("Tab");
    assert_eq!(tester.semantics().focus, Some(root.id));
    tester.press_key("Enter");
    assert_eq!(tester.view().choice, Some(0));
}
