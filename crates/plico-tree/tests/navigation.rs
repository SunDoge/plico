use plico_renderer::SemanticCurrent;
use plico_tree::testing::prelude::*;

#[test]
fn rtl_breadcrumb_preserves_logical_order_and_exposes_the_current_page() {
    let mut tester = TreeTester::render_with(
        (260., 150.),
        Default::default(),
        |choice: &mut Option<usize>, ui| {
            ui.provide(Direction::Rtl, |ui| {
                if let Some(index) = breadcrumbs(&["Workspace", "Projects", "Plico"])
                    .aria_label("Location")
                    .show(ui)
                {
                    *choice = Some(index);
                }
            });
        },
    );
    let snapshot = tester.semantics();
    let node = |role, label| snapshot.expect_node(role, label);
    let current = node(SemanticRole::Label, "Plico");
    let root = node(SemanticRole::Link, "Workspace");
    let parent = node(SemanticRole::Link, "Projects");
    assert_eq!(current.states.current, Some(SemanticCurrent::Page));
    assert!(root.bounds[0] > parent.bounds[0] && parent.bounds[0] > current.bounds[0]);
    tester.press_key("Tab");
    tester.assert_focused(root.id);
    tester.press_key("Enter");
    assert_eq!(tester.view().model, Some(0));
}
