//! Role-specific interactions for deterministic Tree integration tests.
#![allow(dead_code, reason = "each integration test uses different fixtures")]

use plico_renderer::{FrameSource, SemanticAction, SemanticNode, SemanticRole};
use plico_tree::{TreeTester, TreeView};

#[track_caller]
pub fn node<V: TreeView>(ui: &TreeTester<V>, role: SemanticRole, label: &str) -> SemanticNode {
    ui.semantics()
        .node_by_role(role, label, None)
        .unwrap_or_else(|| panic!("{role:?} with label {label:?} not found"))
        .clone()
}

#[track_caller]
fn action<V: TreeView>(ui: &mut TreeTester<V>, action: SemanticAction) {
    assert!(
        ui.source.handle_semantic_action(action.clone()),
        "{action:?} was not handled"
    );
    ui.frame();
}

#[track_caller]
pub fn activate<V: TreeView>(ui: &mut TreeTester<V>, role: SemanticRole, label: &str) {
    action(
        ui,
        SemanticAction::Click {
            target: node(ui, role, label).id,
        },
    );
}

#[track_caller]
pub fn set_value<V: TreeView>(ui: &mut TreeTester<V>, label: &str, value: f64) {
    action(
        ui,
        SemanticAction::SetNumericValue {
            target: node(ui, SemanticRole::Slider, label).id,
            value,
        },
    );
}
