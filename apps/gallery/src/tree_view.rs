//! Port of Wabou gallery's tree-view.tsx (Apache-2.0), composed from ordinary
//! Plico buttons. This page does not introduce a backend widget or an ARIA tree.
mod retained;
pub use retained::TreePage;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug)]
pub struct TreeNode {
    pub id: &'static str,
    pub label: &'static str,
    pub disabled: bool,
    pub children: &'static [TreeNode],
}
impl TreeNode {
    const fn leaf(id: &'static str, label: &'static str) -> Self {
        Self {
            id,
            label,
            disabled: false,
            children: &[],
        }
    }
    const fn branch(id: &'static str, label: &'static str, children: &'static [TreeNode]) -> Self {
        Self {
            id,
            label,
            disabled: false,
            children,
        }
    }
}
pub const WORKSPACE: &[TreeNode] = &[TreeNode::branch(
    "workspace",
    "Plico",
    &[
        TreeNode::branch(
            "crates",
            "crates",
            &[
                TreeNode::leaf("core", "plico"),
                TreeNode::leaf("runtime", "plico-runtime"),
                TreeNode::leaf("renderer", "plico-renderer"),
            ],
        ),
        TreeNode::branch(
            "apps",
            "apps",
            &[
                TreeNode::leaf("gallery", "gallery"),
                TreeNode::leaf("launcher", "launcher"),
            ],
        ),
        TreeNode {
            id: "target",
            label: "target (ignored)",
            disabled: true,
            children: &[],
        },
    ],
)];
pub const DEPLOYMENTS: &[TreeNode] = &[
    TreeNode::branch(
        "production",
        "Production",
        &[
            TreeNode::leaf("api", "API service"),
            TreeNode::leaf("worker", "Background worker"),
        ],
    ),
    TreeNode::leaf("preview", "Preview"),
];
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeState {
    pub expanded: BTreeSet<String>,
    pub selected: Option<String>,
}
impl Default for TreeState {
    fn default() -> Self {
        Self {
            expanded: ["workspace".into(), "crates".into()].into(),
            selected: Some("core".into()),
        }
    }
}
impl TreeState {
    pub fn deployment() -> Self {
        Self {
            expanded: ["production".into()].into(),
            selected: None,
        }
    }
    pub fn toggle(&mut self, nodes: &[TreeNode], id: &str) -> bool {
        let Some(node) = find(nodes, id) else {
            return false;
        };
        if node.disabled || node.children.is_empty() {
            return false;
        }
        if !self.expanded.remove(id) {
            self.expanded.insert(id.to_owned());
        }
        true
    }
    pub fn select(&mut self, nodes: &[TreeNode], id: &str) -> bool {
        if find(nodes, id).is_none_or(|n| n.disabled) {
            return false;
        }
        self.selected = Some(id.to_owned());
        true
    }
    pub fn expand_all(&mut self, nodes: &[TreeNode]) {
        for node in nodes {
            if !node.children.is_empty() && !node.disabled {
                self.expanded.insert(node.id.into());
                self.expand_all(node.children);
            }
        }
    }
    pub fn visible(&self, nodes: &'static [TreeNode]) -> Vec<(&'static TreeNode, usize)> {
        fn collect(
            state: &TreeState,
            nodes: &'static [TreeNode],
            depth: usize,
            out: &mut Vec<(&'static TreeNode, usize)>,
        ) {
            for node in nodes {
                out.push((node, depth));
                if state.expanded.contains(node.id) && !node.disabled {
                    collect(state, node.children, depth + 1, out);
                }
            }
        }
        let mut rows = Vec::new();
        collect(self, nodes, 0, &mut rows);
        rows
    }
}
pub fn find<'a>(nodes: &'a [TreeNode], id: &str) -> Option<&'a TreeNode> {
    nodes.iter().find_map(|n| {
        if n.id == id {
            Some(n)
        } else {
            find(n.children, id)
        }
    })
}
fn label<'a>(node: &TreeNode, l: &'a dyn plico::Localizer) -> std::borrow::Cow<'a, str> {
    match node.id {
        "production" => l.text("tree-production", "Production"),
        "api" => l.text("tree-api", "API service"),
        "worker" => l.text("tree-worker", "Background worker"),
        "preview" => l.text("tree-preview", "Preview"),
        _ => std::borrow::Cow::Borrowed(node.label),
    }
}
