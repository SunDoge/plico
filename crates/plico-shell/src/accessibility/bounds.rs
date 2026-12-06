use std::collections::HashMap;

use accesskit::{Affine, NodeId, Rect, TreeId, TreeUpdate};

use super::{ROOT_ID, SemanticSnapshot};

pub(super) fn supports_relative(snapshot: &SemanticSnapshot) -> bool {
    snapshot.hosted_text.is_none() && snapshot.input_text.is_empty()
}

/// Keep the retained relative coordinates when only the window's focus moved.
pub(super) fn focus_only_update(
    previous: &SemanticSnapshot,
    current: &SemanticSnapshot,
) -> Option<TreeUpdate> {
    if previous.focus == current.focus
        || previous.root_children != current.root_children
        || previous.modal_root != current.modal_root
        || previous.nodes != current.nodes
    {
        return None;
    }
    let focus = current
        .focus
        .filter(|id| {
            current
                .exposed_node_indices()
                .any(|index| current.nodes[index].id == *id)
        })
        .map_or(ROOT_ID, NodeId);
    Some(TreeUpdate {
        nodes: Vec::new(),
        tree: None,
        tree_id: TreeId::ROOT,
        focus,
    })
}

/// Translate each node relative to its parent so a moving subtree keeps its
/// descendants' local geometry. AT-SPI queries still resolve window coordinates
/// through the ancestor transforms.
pub(super) fn make_relative(update: &mut TreeUpdate) {
    // The complete ordinary semantic tree gives every node bounds. Synthetic
    // text runs and live announcements do not go through this projection.
    let mut parent_origins = HashMap::with_capacity(update.nodes.len());
    for (_, node) in &update.nodes {
        let Some(bounds) = node.bounds() else { return };
        for child in node.children() {
            parent_origins.insert(*child, bounds.origin());
        }
    }
    for (id, node) in &mut update.nodes {
        if *id == ROOT_ID {
            continue;
        }
        let Some(parent_origin) = parent_origins.get(id) else {
            continue;
        };
        let bounds = node.bounds().expect("checked in the parent pass");
        let position = bounds.origin() - *parent_origin;
        node.set_transform(Affine::translate(position));
        node.set_bounds(Rect::new(0., 0., bounds.width(), bounds.height()));
    }
}

#[cfg(test)]
mod tests;
