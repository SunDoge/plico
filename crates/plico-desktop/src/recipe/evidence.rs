use plico_renderer::SemanticSnapshot;
use plico_tree::{
    NodeId, Tree, TreeSource, TreeView,
    widgets::{ButtonVariant, ButtonWidget, TextInputWidget, TextWidget},
};

use super::{Assertion, NodeEvidence, NodeExpectation, RecipeError, failed};

pub(super) fn valid_layout(tree: &Tree, node: NodeId) -> bool {
    tree.rect_of(node).is_none_or(|rect| rect.is_finite())
        && tree
            .mounted_children(node)
            .all(|child| valid_layout(tree, child))
}

pub(super) fn rendered_text(tree: &Tree) -> impl Iterator<Item = &str> {
    let mut pending = vec![tree.root()];
    std::iter::from_fn(move || {
        while let Some(node) = pending.pop() {
            let start = pending.len();
            pending.extend(tree.mounted_children(node));
            pending[start..].reverse();

            if tree.visible_rect_of(node).is_none() {
                continue;
            }
            let Some(widget) = tree.mounted_widget(node) else {
                continue;
            };
            let mounted = widget.as_any();
            if let Some(text) = mounted.downcast_ref::<TextWidget>() {
                return Some(text.content.as_str());
            }
            if let Some(button) = mounted.downcast_ref::<ButtonWidget>()
                && button.variant != ButtonVariant::CustomBase
            {
                return Some(button.label.as_str());
            }
            // Secret inputs never expose their committed text through ime_text.
            if mounted.is::<TextInputWidget>()
                && let Some(value) = widget.ime_text()
            {
                return Some(value);
            }
        }
        None
    })
}

pub(super) fn check<V: TreeView>(
    source: &mut TreeSource<V>,
    assertion: &Assertion,
) -> Result<(), RecipeError> {
    match assertion {
        Assertion::Text { text, present } => {
            let found = rendered_text(&source.tree).any(|label| label == text);
            if found != *present {
                return Err(failed(format!(
                    "text {text:?}: expected present={present}, got {found}"
                )));
            }
        }
        Assertion::Nodes { selector, expect } => {
            let snapshot = source.semantics();
            let matches: Vec<_> = snapshot
                .exposed_nodes()
                .into_iter()
                .filter(|n| {
                    selector.role.as_ref().is_none_or(|r| n.role.as_str() == r)
                        && selector
                            .label
                            .as_ref()
                            .is_none_or(|l| n.label.as_ref() == Some(l))
                        && selector
                            .label_prefix
                            .as_ref()
                            .is_none_or(|p| n.label.as_ref().is_some_and(|l| l.starts_with(p)))
                })
                .collect();
            let nodes = if let Some(index) = selector.occurrence {
                matches.get(index).copied().into_iter().collect()
            } else {
                matches
            };
            let success = match expect {
                NodeExpectation::Exists => !nodes.is_empty(),
                NodeExpectation::Absent => nodes.is_empty(),
                NodeExpectation::Count { count } => nodes.len() == *count,
                NodeExpectation::Enabled { enabled } => {
                    nodes.len() == 1 && nodes[0].disabled != *enabled
                }
                NodeExpectation::Value { value } => {
                    nodes.len() == 1 && nodes[0].value.as_ref() == Some(value)
                }
                NodeExpectation::Selected { selected } => {
                    nodes.len() == 1 && nodes[0].states.selected == Some(*selected)
                }
            };
            if !success {
                return Err(failed(format!(
                    "selector {selector:?}: expected {expect:?}; matched {} nodes: {:?}",
                    nodes.len(),
                    nodes
                        .iter()
                        .map(|node| (&node.label, &node.value, node.disabled))
                        .collect::<Vec<_>>()
                )));
            }
        }
    }
    Ok(())
}
pub(super) fn evidence(snapshot: &SemanticSnapshot) -> Vec<NodeEvidence> {
    snapshot
        .exposed_nodes()
        .into_iter()
        .map(|n| NodeEvidence {
            role: n.role.as_str().into(),
            label: n.label.clone(),
            value: n.value.clone(),
            bounds: n.bounds,
            disabled: n.disabled,
            selected: n.states.selected,
        })
        .collect()
}
