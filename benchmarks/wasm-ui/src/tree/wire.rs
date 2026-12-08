//! Portable records for the reader fixture's flex containers, text and buttons.

use plico_tree::{
    NodeId, Tree,
    prelude::*,
    style::FlexDirection,
    widgets::{ButtonWidget, FlexWidget, TextWidget},
};

#[cfg_attr(
    any(target_arch = "wasm32", feature = "wasm-host"),
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Mark,
    #[cfg(feature = "reader-service")]
    Analyze,
}

#[cfg_attr(
    any(target_arch = "wasm32", feature = "wasm-host"),
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Flex(FlexStyle),
    Text,
    Button { action: Action, disabled: bool },
}

#[cfg_attr(
    any(target_arch = "wasm32", feature = "wasm-host"),
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Clone, Debug, PartialEq)]
pub struct FlexStyle {
    horizontal: bool,
    width: Length,
    height: Length,
    gap: f32,
    align: Option<Align>,
    position: Position,
    left: Length,
    top: Length,
    background: Option<Color>,
    border: Option<(f32, Color)>,
}

#[cfg_attr(
    any(target_arch = "wasm32", feature = "wasm-host"),
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize),
    rkyv(serialize_bounds(__S: rkyv::ser::Writer + rkyv::ser::Allocator, __S::Error: rkyv::rancor::Source)),
    rkyv(deserialize_bounds(__D::Error: rkyv::rancor::Source)),
    rkyv(bytecheck(bounds(__C: rkyv::validation::ArchiveContext, __C::Error: rkyv::rancor::Source)))
)]
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: Kind,
    pub text: String,
    #[cfg_attr(any(target_arch = "wasm32", feature = "wasm-host"), rkyv(omit_bounds))]
    children: Vec<Node>,
}

impl Node {
    pub fn has_text(&self, label: &str) -> bool {
        self.text == label || self.children.iter().any(|node| node.has_text(label))
    }

    pub fn has_action(&self, action: Action) -> bool {
        matches!(self.kind, Kind::Button { action: found, .. } if found == action)
            || self.children.iter().any(|node| node.has_action(action))
    }
}

pub(super) fn capture(tree: &mut Tree, targets: &super::Targets) -> Vec<Node> {
    let semantics = tree.build_semantic_snapshot();
    fn node(
        tree: &Tree,
        id: NodeId,
        targets: &super::Targets,
        semantic_nodes: &[plico_renderer::SemanticNode],
    ) -> Node {
        let widget = tree.mounted_widget(id).expect("reader widget");
        if let Some(flex) = widget.as_any().downcast_ref::<FlexWidget>() {
            let style = flex.box_style();
            return Node {
                kind: Kind::Flex(FlexStyle {
                    horizontal: flex.direction() == FlexDirection::Row,
                    width: style.width,
                    height: style.height,
                    gap: style.gap,
                    align: style.align,
                    position: style.position,
                    left: style.inset_left,
                    top: style.inset_top,
                    background: style.background,
                    border: style.border_color.map(|color| (style.border_width, color)),
                }),
                text: String::new(),
                children: tree
                    .mounted_children(id)
                    .map(|child| node(tree, child, targets, semantic_nodes))
                    .collect(),
            };
        }
        let semantics = semantic_nodes
            .iter()
            .find(|semantics| semantics.id == id.raw())
            .expect("reader semantic label");
        let kind = if widget.as_any().is::<TextWidget>() {
            Kind::Text
        } else if widget.as_any().is::<ButtonWidget>() {
            Kind::Button {
                action: targets.action(id).expect("reader button action"),
                disabled: semantics.disabled,
            }
        } else {
            panic!("unsupported reader widget");
        };
        Node {
            kind,
            text: semantics.label.clone().expect("reader label"),
            children: Vec::new(),
        }
    }
    tree.mounted_children(tree.root())
        .map(|id| node(tree, id, targets, &semantics.nodes))
        .collect()
}

#[cfg(feature = "wasm-host")]
impl FlexStyle {
    fn builder(&self) -> plico_tree::widgets::Flex {
        let flex = if self.horizontal { row() } else { column() };
        let mut flex = flex
            .width(self.width)
            .height(self.height)
            .gap(self.gap)
            .position(self.position);
        if let Some(align) = self.align {
            flex = flex.align(align);
        }
        if self.position == Position::Absolute {
            flex = flex.absolute(self.left, self.top);
        }
        if let Some(background) = self.background {
            flex = flex.background(background);
        }
        if let Some((width, color)) = self.border {
            flex = flex.border(width, color);
        }
        flex
    }
}

#[cfg(feature = "wasm-host")]
pub fn replay(ui: &mut Ui<'_>, nodes: &[Node], clicks: &mut Vec<Action>) {
    for (index, node) in nodes.iter().enumerate() {
        match &node.kind {
            Kind::Flex(style) => {
                style
                    .builder()
                    .key(("reader node", index))
                    .show(ui, |ui| replay(ui, &node.children, clicks));
            }
            Kind::Text => text(node.text.as_str())
                .key(("reader node", index))
                .show(ui),
            Kind::Button { action, disabled } => {
                if button(node.text.as_str())
                    .key(("reader action", *action))
                    .disabled(*disabled)
                    .show(ui)
                    .clicked()
                {
                    clicks.push(*action);
                }
            }
        }
    }
}

#[cfg(feature = "wasm-host")]
pub fn validate(nodes: &[Node]) {
    fn walk(nodes: &[Node], depth: usize, remaining: &mut usize) {
        assert!(
            depth < 8 && nodes.len() <= *remaining,
            "reader frame exceeds fixture limits"
        );
        *remaining -= nodes.len();
        for node in nodes {
            if let Kind::Flex(style) = &node.kind {
                let finite = |length| match length {
                    Length::Px(value) | Length::Percent(value) => value.is_finite(),
                    Length::Auto => true,
                };
                assert!(
                    [style.width, style.height, style.left, style.top]
                        .into_iter()
                        .all(finite)
                );
                assert!(style.gap.is_finite());
                assert!(style.border.is_none_or(|(width, _)| width.is_finite()));
                walk(&node.children, depth + 1, remaining);
            } else {
                assert!(node.children.is_empty(), "reader leaf has children");
            }
        }
    }
    walk(nodes, 0, &mut 530);
}

#[cfg(all(
    feature = "tree-patch",
    any(target_arch = "wasm32", feature = "wasm-host")
))]
#[path = "wire/patch.rs"]
pub mod patch;
